{
  lib,
  pkg-config,
  rustPlatform,
  sqlite,
  versionCheckHook,
  rev ? "dirty",
}:
let
  inherit (lib.trivial) importTOML;
  inherit (lib.sources) cleanSource;
  cargoToml = importTOML ./Cargo.toml;
in
rustPlatform.buildRustPackage {
  pname = "dix-tui";
  version = "${cargoToml.package.version}-${rev}";

  __structuredAttrs = true;
  strictDeps = true;

  # TODO)) Exclude .zed, .envrc, assets, etc.
  src = cleanSource ./.;

  cargoLock = {
    lockFile = ./Cargo.lock;
    allowBuiltinFetchGit = true;
  };

  buildType = "release";
  doCheck = false; # No tests

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ sqlite ];

  doInstallCheck = true;
  nativeInstallCheckInputs = [ versionCheckHook ];

  meta = {
    description = "TUI for diffing nix systems";
    homepage = "https://github.com/daste745/dix-tui";
    license = lib.licenses.gpl3Plus;
    mainProgram = "dix-tui";
    maintainers = [ ];
  };
}
