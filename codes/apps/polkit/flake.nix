{
  description = "SpectreOS polkit authentication agent";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/b6018f87da91d19d0ab4cf979885689b469cdd41";
    libbhoo-src = {
      url = "path:../../libs/libbhoo";
      flake = false;
    };
  };

  outputs = { self, nixpkgs, libbhoo-src }:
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
            polkit
          ];
          spectre-polkit = pkgs.rustPlatform.buildRustPackage {
            pname = "spectre-polkit";
            inherit version;
            src = pkgs.runCommand "spectre-polkit-src" { } ''
              mkdir -p $out/codes/apps/polkit $out/codes/libs/libbhoo
              cp -r ${self}/. $out/codes/apps/polkit/
              cp -r ${libbhoo-src}/. $out/codes/libs/libbhoo/
            '';
            cargoRoot = "codes/apps/polkit";
            buildAndTestSubdir = "codes/apps/polkit";
            cargoLock.lockFile = ./Cargo.lock;
            buildFeatures = [ "wayland" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = runtimeLibs;

            postInstall = ''
              install -Dm644 codes/apps/polkit/assets/org.spectreos.Polkit.desktop \
                $out/share/applications/org.spectreos.Polkit.desktop
            '';

            meta = with pkgs.lib; {
              description = "SpectreOS polkit authentication agent";
              license = licenses.gpl3Only;
              platforms = platforms.linux;
              mainProgram = "spectre-polkit";
            };
          };
        in {
          default = spectre-polkit;
          inherit spectre-polkit;
        });

      apps = forSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/spectre-polkit";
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
            polkit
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
