{
  description = "SpectreOS Calendar — calendar and event scheduler built on libbhoo";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/b6018f87da91d19d0ab4cf979885689b469cdd41";
    spectre-files = {
      url = "path:../files";
      flake = false;
    };
  };

  outputs = { self, nixpkgs, spectre-files }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forSystems = f: nixpkgs.lib.genAttrs systems (system: f system);
      version = nixpkgs.lib.strings.trim (builtins.readFile ./.version);
    in {
      packages = forSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          src = pkgs.runCommand "spectre-calendar-src" { } ''
            mkdir -p $out/calendar $out/files
            cp -r ${self}/. $out/calendar/
            cp -r ${spectre-files}/. $out/files/
          '';
          spectre-calendar = pkgs.rustPlatform.buildRustPackage {
            pname = "spectre-calendar";
            inherit version src;
            cargoRoot = "calendar";
            buildAndTestSubdir = "calendar";
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "--lib" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
            doCheck = false;

            postInstall = ''
              install -Dm644 calendar/assets/org.spectreos.Calendar.desktop \
                $out/share/applications/org.spectreos.Calendar.desktop
            '';

            meta = with pkgs.lib; {
              description = "SpectreOS calendar and event scheduler";
              license = licenses.gpl3Only;
              platforms = platforms.linux;
            };
          };
        in {
          default = spectre-calendar;
          inherit spectre-calendar;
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
              pkg-config
            ];
          };
        });
    };
}
