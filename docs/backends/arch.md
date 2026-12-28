# Arch backend (second)
- Apply the config to a copy of an archiso profile.
- Run `mkarchiso` in a privileged Arch container (Podman by default).
- `brave-bin` and `visual-studio-code-bin` come from the AUR. Build them as a
  non-root user into a local repo. Show the PKGBUILDs to the owner first.
- Make the installed system match the config, not only the live system.
- Offer a pinned package archive date for repeatable builds.
- Study omacom-io/omarchy-iso for installer and offline mirror ideas.
