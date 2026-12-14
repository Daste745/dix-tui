{
  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixpkgs-unstable/nixexprs.tar.zst";
    nib = {
      url = "github:manic-systems/nib";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      nib,
    }:
    let
      inherit (nixpkgs.lib) genAttrs;
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      pkgsFor = system: nixpkgs.legacyPackages.${system};
      eachSystem = f: genAttrs systems (system: f (pkgsFor system));
      rev = self.shortRev or self.dirtyShortRev or "dirty";
    in
    {
      packages = eachSystem (
        pkgs:
        let
          dix-tui = pkgs.callPackage ./package.nix { inherit rev; };
        in
        {
          inherit dix-tui;
          default = dix-tui;
        }
      );

      devShells = eachSystem (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            pkg-config
            sqlite
            cargo
            clippy
            rust-analyzer
            rustc
            (rustfmt.override { asNightly = true; })
          ];
        };
        ci = pkgs.mkShell {
          packages = [
            nib.packages.${pkgs.stdenv.hostPlatform.system}.default
          ];
        };
      });
    };
}
