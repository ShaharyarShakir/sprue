# NixOS backend (first)
- Generate a flake and modules from the config. Keep a flake lock.
- Build with `nixos-rebuild build-image`. Check the image variants in the docs
  (verify an installer ISO variant exists; fallback: nixos-generators or direct
  isoImage module).
- Allow unfree packages only where needed (Brave, VS Code): approved.
