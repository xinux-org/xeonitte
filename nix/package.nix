{
  stdenv,
  appstream-glib,
  cargo,
  desktop-file-utils,
  gdk-pixbuf,
  gettext,
  glib,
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
    hash = "sha256-yjdD/LlSVyOPda8RW357uZSiPXagI8hvzT+f3g6KB7M=";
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
}
