{
  description = "calendar-tui - TUI calendar synced with Google Calendar";

  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
  let
    system = "x86_64-linux";
    pkgs = nixpkgs.legacyPackages.${system};
  in {
    packages.${system}.default = pkgs.rustPlatform.buildRustPackage {
      pname = "calendar-tui";
      version = "0.1.0";
      src = ./.;
      cargoLock.lockFile = ./Cargo.lock;
      meta = {
        description = "A TUI calendar that syncs directly with Google Calendar";
        license = pkgs.lib.licenses.mit;
        mainProgram = "calendar-tui";
      };
    };
  };
}
