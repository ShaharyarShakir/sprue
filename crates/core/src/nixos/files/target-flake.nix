{
  description = "Sprue system (generated)";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
  outputs = { nixpkgs, ... }:
    let cfg = builtins.fromJSON (builtins.readFile ./sprue.json);
    in {
      nixosConfigurations.${cfg.hostname} = nixpkgs.lib.nixosSystem {
        system = "x86_64-linux";
        modules = [ ./target.nix ];
      };
    };
}
