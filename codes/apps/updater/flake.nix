{
  description = "SpectreOS Updater — signed Nix delta OTA updater and generation manager built on libbhoo";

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
          runtimeLibs = with pkgs; [
            libglvnd
            mesa
            wayland
            libxkbcommon
          ];
          spectre-updater = pkgs.rustPlatform.buildRustPackage {
            pname = "spectre-updater";
            inherit version;
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            buildFeatures = [ "wayland" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = runtimeLibs;
            doCheck = false;

            postInstall = ''
              install -Dm644 assets/org.spectreos.Updater.desktop \
                $out/share/applications/org.spectreos.Updater.desktop
              install -Dm644 assets/org.spectreos.Updater.svg \
                $out/share/icons/hicolor/scalable/apps/org.spectreos.Updater.svg
            '';

            meta = with pkgs.lib; {
              description = "SpectreOS signed Nix delta OTA updater and generation manager";
              license = licenses.gpl3Only;
              platforms = platforms.linux;
              mainProgram = "spectre-updater";
            };
          };
        in {
          default = spectre-updater;
          inherit spectre-updater;
        });

      apps = forSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/spectre-updater";
        };
      });

      devShells = forSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          runtimeLibs = with pkgs; [
            libglvnd
            mesa
            wayland
            libxkbcommon
          ];
        in {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              clippy
              rustfmt
              pkg-config
            ];
            buildInputs = runtimeLibs;
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
          };
        });
    };
}
