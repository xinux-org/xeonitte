{
  inputs = {
    crane.url = "git+https://git.oss.uzinfocom.uz/mirrors/crane?ref=master&shallow=1";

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
    inputs@{
      self,
      crane,
      flake-parts,
      ...
    }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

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
          system,
          ...
        }:
        let
          craneLib = crane.mkLib pkgs;

          getLibFolder = pkg: "${pkg}/lib";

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
              # TODO: deprecate distinst crate.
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

            buildInputs = with pkgs; [
              pkg-config

              gtk4
              glib
              glibc
              libc
              glibmm_2_4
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

          _module.args.pkgs = import inputs.nixpkgs {
            inherit system;
            overlays = [ inputs.self.overlays.default ];
          };

          overlayAttrs = { inherit (config.packages) xeonitte; };

          packages = {
            default = config.packages.xeonitte;
            xeonitte = pkgs.callPackage ./nix/package.nix { };
          };

          checks = {
            auto-start = pkgs.callPackage ./nix/auto-start.nix { inherit inputs; };

            clippy = craneLib.cargoClippy (
              commonArgs
              // {
                inherit cargoArtifacts;

                postPatch = ''
                  substitute src/config.rs.in src/config.rs \
                    --replace-fail '@APP_ID@' '"uz.xinux.Xeonitte"' \
                    --replace-fail '@GETTEXT_PACKAGE@' '"xeonitte"' \
                    --replace-fail '@LOCALEDIR@' '"${placeholder "out"}/share/locale"' \
                    --replace-fail '@PKGDATADIR@' '"${placeholder "out"}/share/xeonitte"' \
                    --replace-fail '@SYSCONFDIR@' '"${placeholder "out"}/etc"' \
                    --replace-fail '@LIBEXECDIR@' '"${placeholder "out"}/libexec"' \
                    --replace-fail '@PROFILE@' '""' \
                    --replace-fail '@VERSION@' '"0.1.1"'
                '';
              }
            );
          };

          devShells = {
            default = config.devShells.xeonitte;
            xeonitte = pkgs.mkShell {
              inherit (config.pre-commit) shellHook;

              # do not include polkit in devShell.
              inputsFrom = [
                (config.packages.xeonitte.overrideAttrs (oldAttrs: {
                  nativeBuildInputs = lib.remove pkgs.polkit oldAttrs.nativeBuildInputs;
                }))
              ];

              packages = with pkgs; [
                config.treefmt.build.wrapper

                nixd
                just
                clippy
                statix
                deadnix
                cargo-audit
                rust-analyzer

                dbus
                bacon
                parted
                openssl
                e2fsprogs
                cryptsetup
                dosfstools
                util-linux
              ];

              RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
              PKG_CONFIG_PATH = "${pkgs.polkit.dev}/lib/pkgconfig";
              RUSTC_WRAPPER = "";
              RUSTFLAGS = "";
              "CARGO_TARGET_${pkgs.stdenv.hostPlatform.rust.cargoEnvVarTarget}_LINKER" = "cc";
              NIX_LDFLAGS = "-L${(getLibFolder pkgs.libiconv)} -L${(getLibFolder pkgs.pkg-config)} -L${(getLibFolder pkgs.dbus.dev)}";
              LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (
                with pkgs;
                [
                  gcc
                  libiconv
                  llvmPackages.llvm
                  dbus.dev
                ]
              );
            };
          };

          treefmt = {
            projectRootFile = "flake.nix";
            programs.nixfmt.enable = true;
            programs.rustfmt.enable = true;
            settings.global.excludes = [ "config/**" ];
          };
        };

      flake = { config, ... }: {
        hydraJobs = config.packages.x86_64-linux;

        nixosModules.xeonitte = {
          imports = [
            ./nix/module.nix
          ];
          nixpkgs.overlays = [ self.overlays.default ];
        };
      };
    };
}
