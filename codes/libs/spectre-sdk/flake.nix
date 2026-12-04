{
  description = "spectre-sdk — Core SpectreOS OS services SDK";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/b6018f87da91d19d0ab4cf979885689b469cdd41";
  };

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forSystems = f: nixpkgs.lib.genAttrs systems (system: f system);
      version = nixpkgs.lib.strings.trim (builtins.readFile ./.version);
    in {
      packages = forSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          spectre-sdk = pkgs.rustPlatform.buildRustPackage {
            pname = "spectre-sdk";
            inherit version;
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "--lib" ];
            doCheck = true;

            meta = with pkgs.lib; {
              description = "Core SpectreOS OS services SDK";
              license = licenses.gpl3Only;
              platforms = platforms.linux;
            };
          };
        in {
          default = spectre-sdk;
          inherit spectre-sdk;
        });

      devShells = forSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
        in {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              clippy
              rustfmt
            ];
          };
        });
    };
}
