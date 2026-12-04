{
  description = "SpectreOS default on-screen keyboard (spectre-keyboard)";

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
            systemd
          ];
          spectre-keyboard = pkgs.rustPlatform.buildRustPackage {
            pname = "spectre-keyboard";
            inherit version;
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            buildFeatures = [ "osk" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = runtimeLibs;
            doCheck = false;

            postInstall = ''
              install -Dm644 assets/org.spectreos.Keyboard.desktop \
                $out/share/applications/org.spectreos.Keyboard.desktop
              install -Dm644 assets/services/org.spectreos.OSK0.service \
                $out/share/dbus-1/services/org.spectreos.OSK0.service
              install -Dm644 assets/services/org.spectreos.OSK.service \
                $out/lib/systemd/user/org.spectreos.OSK.service
            '';

            meta = with pkgs.lib; {
              description = "SpectreOS default on-screen keyboard built in Rust with libbhoo";
              license = licenses.gpl3Only;
              platforms = platforms.linux;
              mainProgram = "spectre-keyboard";
            };
          };
        in {
          default = spectre-keyboard;
          inherit spectre-keyboard;
        });

      apps = forSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/spectre-keyboard";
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
            systemd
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
