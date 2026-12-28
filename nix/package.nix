{
  stdenv,
  appstream-glib,
  cargo,
  desktop-file-utils,
  gdk-pixbuf,
  gettext,
  glib,
  lib,
  gnome-desktop,
  adwaita-icon-theme,
  gtk4,
  libadwaita,
  libgweather,
  meson,
  ninja,
  openssl,
  parted,
  pkg-config,
  rustc,
  rustPlatform,
  vte-gtk4,
  wrapGAppsHook4,
  util-linux,
  dosfstools,
  e2fsprogs,
  systemd,
  dbus,
  zlib,
  disko,
  cryptsetup,
  aws-lc,
  polkit,
  ...
}:
stdenv.mkDerivation {
  pname = "xeonitte";
  version = "0.1.0";

  src = [ ../. ];

  cargoDeps = rustPlatform.fetchCargoVendor {
    src = ../.;

    cargoLock = {
      lockFile = ../Cargo.lock;
      allowBuiltinFetchGit = true;
    };
  };

  nativeBuildInputs = [
    appstream-glib
    meson
    ninja
    cargo
    pkg-config
    gettext
    desktop-file-utils
    rustc
    rustPlatform.cargoSetupHook
    wrapGAppsHook4
    cryptsetup
    disko
    polkit
  ];

  buildInputs = [
    desktop-file-utils
    gdk-pixbuf
    glib
    gnome-desktop
    adwaita-icon-theme
    gtk4
    libadwaita
    libgweather
    openssl
    parted
    rustPlatform.bindgenHook
    vte-gtk4
    cryptsetup
    systemd.dev
    dbus.dev
    zlib
    aws-lc
  ];

  postFixup = ''
    wrapProgram $out/libexec/xeonitte-helper \
      --prefix PATH : ${
        lib.makeBinPath [
          cryptsetup
          dosfstools
          e2fsprogs
          parted
          util-linux
        ]
      }
  '';
}
