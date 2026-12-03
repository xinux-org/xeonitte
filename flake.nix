{
  inputs = {
    nixpkgs.url = "git+https://git.oss.uzinfocom.uz/xinux/nixpkgs?ref=nixos-unstable&shallow=1";

    flake-parts = {
      url = "git+https://git.oss.uzinfocom.uz/mirrors/flake-parts.git?ref=main&shallow=1";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };

    treefmt-nix = {
      url = "git+https://git.oss.uzinfocom.uz/mirrors/treefmt-nix.git?ref=main&shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    git-hooks = {
      url = "git+https://git.oss.uzinfocom.uz/mirrors/git-hooks.nix.git?ref=master&shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    inputs@{ flake-parts, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [ "x86_64-linux" ];

      imports = with inputs; [
        git-hooks.flakeModule
        treefmt-nix.flakeModule
      ];

      perSystem = { pkgs, config, ... }: {
        pre-commit.settings.hooks.treefmt.enable = true;

        packages = {
          default = config.packages.xeonitte;
          xeonitte = pkgs.callPackage ./packages/xeonitte { };
        };

        devShells = {
          default = config.devShells.xeonitte;
          xeonitte = pkgs.mkShell {
            inherit (config.pre-commit) shellHook;
            inputsFrom = [ config.packages.xeonitte ];

            packages = with pkgs; [
              nixd
              statix
              deadnix
              rust-analyzer
            ];
          };
        };

        treefmt = {
          projectRootFile = "flake.nix";
          programs.nixfmt.enable = true;
          programs.rustfmt.enable = true;
          settings.global.excludes = [ "config/**" ];
        };
      };
    };
}
