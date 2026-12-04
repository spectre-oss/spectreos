{
  description = "Wisp — the unified SpectreOS Wayland Compositor, System UI & Launcher";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/b6018f87da91d19d0ab4cf979885689b469cdd41";
    spectre-settings = {
      url = "path:../settings";
      flake = false;
    };
    spectre-files = {
      url = "path:../files";
      flake = false;
    };
    spectre-calendar = {
      url = "path:../calendar";
      flake = false;
    };
  };

  outputs = { self, nixpkgs, spectre-settings, spectre-files, spectre-calendar }:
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
            libdrm
            mesa
            wayland
            libxkbcommon
            systemd
            libinput
            seatd
          ];
          src = pkgs.runCommand "wisp-src" { } ''
            mkdir -p $out/wisp $out/settings $out/files $out/calendar
            cp -r ${self}/. $out/wisp/
            cp -r ${spectre-settings}/. $out/settings/
            cp -r ${spectre-files}/. $out/files/
            cp -r ${spectre-calendar}/. $out/calendar/
          '';
          mkWisp = features:
            pkgs.rustPlatform.buildRustPackage {
              pname = "wisp";
              inherit version src;
              cargoRoot = "wisp";
              buildAndTestSubdir = "wisp";
              cargoLock.lockFile = ./Cargo.lock;
              buildFeatures = features;
              nativeBuildInputs = [ pkgs.pkg-config ];
              buildInputs = runtimeLibs;
              doCheck = false;

              postInstall = ''
                install -Dm644 wisp/assets/org.spectreos.Wisp.desktop \
                  $out/share/applications/org.spectreos.Wisp.desktop
              '';

              meta = with pkgs.lib; {
                description = "Wisp — the unified SpectreOS Wayland Compositor, System UI & Launcher";
                license = licenses.gpl3Only;
                platforms = platforms.linux;
                mainProgram = "wisp";
              };
            };
          wisp = mkWisp [ "compositor" ];
          wisp-wayland = mkWisp [ "wayland" ];
        in {
          default = wisp;
          inherit wisp wisp-wayland;
        });

      apps = forSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/wisp";
        };
        wayland = {
          type = "app";
          program = "${self.packages.${system}.wisp-wayland}/bin/wisp";
        };
      });

      devShells = forSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          runtimeLibs = with pkgs; [
            libglvnd
            libdrm
            mesa
            wayland
            libxkbcommon
            systemd
            libinput
            seatd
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
