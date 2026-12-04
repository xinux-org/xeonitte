{
  inputs = {
    crane.url = "github:ipetkov/crane";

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
    inputs@{ crane, flake-parts, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [ "x86_64-linux" ];

      imports = with inputs; [
        git-hooks.flakeModule
        treefmt-nix.flakeModule
        flake-parts.flakeModules.easyOverlay
      ];

      perSystem =
        {
          lib,
          pkgs,
          config,
          ...
        }:
        let
          craneLib = crane.mkLib pkgs;

          baseArgs = {
            strictDeps = true;
            src = lib.cleanSourceWith {
              src = ./.;
              name = "source";
              filter =
                path: type:
                builtins.match ".*\.rs\.in$" path != null
                || builtins.match ".*locale_codes\.txt$" path != null
                || (craneLib.filterCargoSources path type);
            };
          };

          cargoVendorDir = craneLib.vendorCargoDeps (
            baseArgs
            // {
              overrideVendorGitCheckout =
                ps: drv:
                if lib.any (p: lib.hasPrefix "git+https://git.oss.uzinfocom.uz/xinux/distinst" p.source) ps then
                  drv.overrideAttrs (oldAttrs: {
                    postPatch =
                      let
                        paths = [
                          "cli"
                          "ffi"
                          "crates/hardware"
                          "crates/os-detect"
                          "crates/fstab-generate"
                        ];
                      in
                      lib.concatStringsSep "\n" (
                        lib.map (path: ''
                          substituteInPlace ${path}/Cargo.toml \
                            --replace-fail "readme = \"README.md\"" ""
                        '') paths
                      );
                  })
                else
                  drv;
            }
          );

          commonArgs = baseArgs // {
            nativeBuildInputs = with pkgs; [
              pkg-config
              rustPlatform.bindgenHook
            ];

            # TODO: create src/config.rs

            buildInputs = with pkgs; [
              gtk4
              glib
              clang
              cairo
              pango
              parted
              dbus.dev
              vte-gtk4
              gdk-pixbuf
              libadwaita
              systemd.dev
              libgweather
              gnome-desktop
            ];

            inherit cargoVendorDir;
          };

          cargoArtifacts = craneLib.buildDepsOnly commonArgs;
        in
        {
          pre-commit.settings.hooks.treefmt.enable = true;

          overlayAttrs = { inherit (config.packages) xeonitte; };

          packages = {
            default = config.packages.xeonitte;
            xeonitte = pkgs.callPackage ./nix/package.nix { };
          };

          checks = {
            clippy = craneLib.cargoClippy (commonArgs // { inherit cargoArtifacts; });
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

      flake.nixosModules.xeonitte = ./nix/module.nix;
    };
}
