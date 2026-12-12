{
  description = "PrepOS - Cloud Kitchen Platform (Cloudflare Workers + Supabase + Upstash)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
      in
      {
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            rustc
            cargo
            rustfmt
            clippy
            llvmPackages.lld
            binaryen
            worker-build
            pkg-config
            openssl
            sqlite
            libiconv
          ];

          shellHook = ''
            export RUST_BACKTRACE=1
          '';
        };
      });
}
