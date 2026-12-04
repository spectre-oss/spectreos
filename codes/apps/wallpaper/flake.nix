{
  description = "SpectreOS Wallpaper & Style — Android 13 wallpaper picker, Material You palette manager, and bundled Live Wallpaper engine built on libbhoo";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/b6018f87da91d19d0ab4cf979885689b469cdd41";
    libbhoo = {
      url = "path:../../libs/libbhoo";
      flake = false;
    };
    libbhoo-wayland = {
      url = "path:../../libs/libbhoo-wayland";
      flake = false;
    };
    spectre-sdk = {
      url = "path:../../libs/spectre-sdk";
      flake = false;
    };
    spectre-files = {
      url = "path:../files";
      flake = false;
    };
  };

  outputs = { self, nixpkgs, libbhoo, libbhoo-wayland, spectre-sdk, spectre-files }:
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
          src = pkgs.runCommand "spectre-wallpaper-src" { } ''
            mkdir -p $out/codes/apps/wallpaper $out/codes/apps/files \
              $out/codes/libs/libbhoo $out/codes/libs/libbhoo-wayland $out/codes/libs/spectre-sdk
            cp -r ${self}/. $out/codes/apps/wallpaper/
            cp -r ${spectre-files}/. $out/codes/apps/files/
            cp -r ${libbhoo}/. $out/codes/libs/libbhoo/
            cp -r ${libbhoo-wayland}/. $out/codes/libs/libbhoo-wayland/
            cp -r ${spectre-sdk}/. $out/codes/libs/spectre-sdk/
          '';
          spectre-wallpaper = pkgs.rustPlatform.buildRustPackage {
            pname = "spectre-wallpaper";
            inherit version src;
            cargoRoot = "codes/apps/wallpaper";
            buildAndTestSubdir = "codes/apps/wallpaper";
            cargoLock.lockFile = ./Cargo.lock;
            buildFeatures = [ "wayland" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = runtimeLibs;
            doCheck = false;

            postInstall = ''
              install -Dm644 codes/apps/wallpaper/assets/org.spectreos.Wallpaper.desktop \
                $out/share/applications/org.spectreos.Wallpaper.desktop
              install -Dm644 codes/apps/wallpaper/assets/org.spectreos.Wallpaper.svg \
                $out/share/icons/hicolor/scalable/apps/org.spectreos.Wallpaper.svg
              install -Dm644 codes/apps/wallpaper/assets/live/org.spectreos.live.aurora.desktop \
                $out/share/spectreos/wallpapers/live/org.spectreos.live.aurora.desktop
              install -Dm644 codes/apps/wallpaper/assets/live/org.spectreos.live.ripples.desktop \
                $out/share/spectreos/wallpapers/live/org.spectreos.live.ripples.desktop
            '';

            meta = with pkgs.lib; {
              description = "SpectreOS Android 13 Wallpaper & Style application and Live Wallpaper engine";
              license = licenses.gpl3Only;
              platforms = platforms.linux;
              mainProgram = "spectre-wallpaper";
            };
          };
        in {
          default = spectre-wallpaper;
          inherit spectre-wallpaper;
        });

      apps = forSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/spectre-wallpaper";
        };
        live-wallpaper = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/spectre-live-wallpaper";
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
