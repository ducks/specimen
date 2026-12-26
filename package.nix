{ lib, rustPlatform, cmake, pkg-config, sqlite }:

rustPlatform.buildRustPackage {
  pname = "specimen";
  version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;
  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./src
      ./web/app.js
      ./web/style.css
      ./clients/specimen.py
      ./clients/specimen.ts
      ./clients/conformance.py
      ./clients/element/index.js
      ./docs/protocol
      ./examples/foundry.toml
      ./schemas/openapi.yaml
      ./fixtures/v1/DejaVuSans.ttf
      ./fixtures/v1/latin.png
      ./fixtures/v1/arabic.png
    ];
  };
  cargoLock.lockFile = ./Cargo.lock;
  nativeBuildInputs = [ cmake pkg-config ];
  buildInputs = [ sqlite ];
  dontUseCmakeConfigure = true;
  # Use the AWS-LC sources pinned by aws-lc-sys in Cargo.lock.
  preBuild = "unset AWS_LC_SYS_USE_SYSTEM";
  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck
    test "$("$out/bin/specimen" --version)" = "specimen $version"
    runHook postInstallCheck
  '';
  meta = {
    description = "Serve a type catalog and render private font proofs";
    mainProgram = "specimen";
    platforms = [ "x86_64-linux" "aarch64-linux" ];
    license = lib.licenses.mit;
  };
}
