{
  description = "libbhoo-wayland — Native SpectreOS Wayland platform runtime for libbhoo";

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
          ];
          libbhoo-wayland = pkgs.rustPlatform.buildRustPackage {
            pname = "libbhoo-wayland";
            inherit version;
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "--lib" ];
            nativeBuildInputs = [ pkgs.pkg-config ];
            buildInputs = runtimeLibs;
            doCheck = true;

            meta = with pkgs.lib; {
              description = "Native SpectreOS Wayland platform runtime for libbhoo";
              license = licenses.gpl3Only;
              platforms = platforms.linux;
            };
          };
        in {
          default = libbhoo-wayland;
          inherit libbhoo-wayland;
        });

      devShells = forSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          runtimeLibs = with pkgs; [
            libglvnd
            mesa
            wayland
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
