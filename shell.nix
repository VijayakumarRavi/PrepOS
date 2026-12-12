{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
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
}
