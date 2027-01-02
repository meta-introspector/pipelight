{
  description = "Pipelight - Tiny automation pipelines";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    flake-utils.url = "github:numtide/flake-utils";
    flake-parts.url = "github:hercules-ci/flake-parts";
  };

  outputs = {
    self,
    nixpkgs,
    rust-overlay,
    flake-utils,
    flake-parts,
  } @ inputs:
    flake-parts.lib.mkFlake {
      inherit inputs;
    } {
      flake = {
        nixosModules = rec {
          # default = pipelight-init;
          pipelight-init = ./modules/default.nix;
        };
      };
      systems =
        flake-utils.lib.allSystems;
      perSystem = {
        config,
        self,
        inputs,
        pkgs,
        system,
        ...
      }: let
        overlays = [(import rust-overlay)];
        pkgs = import nixpkgs {
          inherit system overlays;
        };
        pipelight = pkgs.callPackage ./package.nix {};
      in {
        packages.default = pipelight;
        # Explicit alias for users who only want the remote-install CLI.
        packages.pipelight-remote = pipelight;
        apps.default = {
          type = "app";
          program = "${pipelight}/bin/pipelight";
        };
        apps.pipelight-remote = {
          type = "app";
          program = "${pipelight}/bin/pipelight";
        };
        devShells.default = pkgs.callPackage ./shell.nix {};
      };
    };
}
