# Additions to the iso-installer image.
{ lib, pkgs, ... }:
let
  cfg = builtins.fromJSON (builtins.readFile ./target/sprue.json);
  sprueInstall = pkgs.writeShellApplication {
    name = "sprue-install";
    runtimeInputs = with pkgs; [ util-linux gptfdisk dosfstools e2fsprogs curl ];
    text = ''
      TARGET=${./target}
    '' + builtins.readFile ./install.sh;
  };
in
{
  nix.settings.experimental-features = [ "nix-command" "flakes" ];
  # Only the image variant has this option.
  image.modules.iso-installer = { image.baseName = lib.mkForce "sprue-${cfg.name}"; };
  environment.systemPackages = [ sprueInstall ];
  # Same layout as the installed system, so the password is typed the same way.
  services.xserver.xkb.layout = cfg.keyboard;
  console.useXkbConfig = true;
  # Serial console as well as the screen: headless installs and the VM test.
  boot.kernelParams = [ "console=ttyS0,115200" "console=tty0" ];
  services.getty.helpLine = lib.mkAfter ''

    Install ${cfg.name}: connect to the network (nmtui), then run: sudo sprue-install
  '';
}
