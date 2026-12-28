{
  description = "Sprue dev shell";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
    in {
      devShells.${system}.default = pkgs.mkShell {
        packages = with pkgs; [ rustc cargo clippy rustfmt rust-analyzer pkg-config qemu xorriso ];
        SPRUE_OVMF_CODE = "${pkgs.OVMF.fd}/FV/OVMF_CODE.fd";
        SPRUE_OVMF_VARS = "${pkgs.OVMF.fd}/FV/OVMF_VARS.fd";
      };
    };
}
