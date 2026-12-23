{
  lib,
  pkgs,
  config,
  ...
}:

with lib;
let
  cfg = config.xeonitte;
  xeonitte-autostart = pkgs.makeAutostartItem {
    name = "uz.xinux.Xeonitte";
    package = pkgs.xeonitte;
  };
in
{
  options.xeonitte = with types; {
    enable = mkEnableOption "Enable Xeonitte Installer";
    config = mkOption {
      type = path;
      default = "${pkgs.xeonitte}/etc/xeonitte";
      description = "Xeonitte configuration location";
    };
  };

  config = mkIf cfg.enable {
    environment.systemPackages = with pkgs; [
      xeonitte
      xeonitte-autostart
    ];
    environment.etc."xeonitte".source = cfg.config;
  };
}
