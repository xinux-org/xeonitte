{
  inputs = {
    nixpkgs.url = "git+https://git.oss.uzinfocom.uz/xinux/nixpkgs?ref=nixos-unstable&shallow=1";

    disko = {
      url = "git+https://git.oss.uzinfocom.uz/mirrors/disko?ref=master&shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      disko,
      nixpkgs,
      ...
    }:
    let
      pkgs = import nixpkgs { system = "x86_64-linux"; };

      diskoLib = pkgs.callPackage "${disko}/lib" {
        lib = nixpkgs.lib;
        eval-config = import "${nixpkgs}/nixos/lib/eval-config.nix";
        qemu-common = import "${nixpkgs}/nixos/lib/qemu-common.nix";
        makeTest = import "${nixpkgs}/nixos/tests/make-test-python.nix";
      };

      manifest = (pkgs.lib.importTOML ../Cargo.toml).workspace.package;

      testConfig = pkgs.rustPlatform.buildRustPackage {
        name = "test-config";
        version = manifest.version;

        src = ../.;
        buildAndTestSubdir = "test-config";

        cargoLock = {
          lockFile = ../Cargo.lock;
          allowBuiltinFetchGit = true;
        };

        nativeBuildInputs = with pkgs; [
          pkg-config
          rustPlatform.bindgenHook
        ];
        buildInputs = with pkgs; [ parted ];
      };

      generatedConfigs = pkgs.runCommand "generated-disks-config" { buildInputs = [ testConfig ]; } ''
        test-config $out
      '';
    in
    {
      # Run all:   nix flake check
      # Run one:   nix build .#checks.x86_64-linux.canonical-no-swap
      checks.x86_64-linux = import ./tests { inherit pkgs diskoLib generatedConfigs; };

      packages.x86_64-linux = {
        default = generatedConfigs;
        test-config = testConfig;
      };
    };

}
