# The installed system. All values come from sprue.json, so config text is
# never spliced into Nix source.
{ config, lib, pkgs, ... }:
let
  cfg = builtins.fromJSON (builtins.readFile ./sprue.json);
  # Written by the installer. Absent when Sprue evaluates this at build time.
  user =
    if builtins.pathExists ./local.json
    then (builtins.fromJSON (builtins.readFile ./local.json)).username
    else "sprue";
  installed = builtins.pathExists ./hardware-configuration.nix;
  wanted = map (n: { name = n; pkg = lib.getAttrFromPath (lib.splitString "." n) pkgs; }) cfg.nixos.packages;
  hyprlandConfig = pkgs.runCommand "hyprland.lua" { layout = cfg.keyboard; } ''
    substitute ${config.programs.hyprland.package}/share/hypr/hyprland.lua $out \
      --replace-fail 'kb_layout  = "us"' "kb_layout  = \"$layout\""
  '';
in
{
  imports = lib.optional installed ./hardware-configuration.nix;
  fileSystems = lib.mkIf (!installed) { "/" = { device = "/dev/disk/by-label/nixos"; fsType = "ext4"; }; };

  system.stateVersion = "26.11";
  nix.settings.experimental-features = [ "nix-command" "flakes" ];
  # Only Brave and VS Code are approved as unfree.
  nixpkgs.config.allowUnfreePredicate = p: builtins.elem (lib.getName p) [ "brave" "vscode" ];

  boot.loader.systemd-boot.enable = true;
  boot.loader.efi.canTouchEfiVariables = true;
  hardware.enableRedistributableFirmware = true;
  zramSwap.enable = true;

  networking.hostName = cfg.hostname;
  networking.networkmanager.enable = true;
  time.timeZone = cfg.timezone;
  i18n.defaultLocale = cfg.locale;
  services.xserver.xkb.layout = cfg.keyboard;
  console.useXkbConfig = true;

  programs.hyprland.enable = true;
  environment.etc."xdg/hypr/hyprland.lua".source = hyprlandConfig;
  services.greetd = {
    enable = true;
    settings.default_session.command = "${pkgs.tuigreet}/bin/tuigreet --time --cmd start-hyprland";
  };

  users.groups.plugdev = { };
  users.users.${user} = {
    isNormalUser = true;
    extraGroups = [ "wheel" "networkmanager" "dialout" "plugdev" ];
  };
  # Debug probe access.
  services.udev.packages = lib.filter (p: lib.getName p == "openocd") (map (w: w.pkg) wanted);

  environment.systemPackages = [ pkgs.kitty pkgs.hyprlauncher ] ++ map (w: w.pkg) wanted;
  # What the config asked for, for the install test and for humans.
  environment.etc."sprue/packages".text =
    lib.concatMapStrings (w: "${w.name} ${lib.getBin w.pkg}\n") wanted;
}
