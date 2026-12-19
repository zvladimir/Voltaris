# Kontribui

Dankon, ke vi rigardas Voltaris.

## Raporti cimon

Malfermu issue kun:

- kion vi faris kaj kion vi atendis,
- la projekta dosiero, se la cimo bezonas unu (unue forigu ĉion privatan),
- la operaciumo, la versio de Voltaris kaj, por simuladaj problemoj, la motoro
  (enkonstruita aŭ ngspice),
- la protokolo `voltaris-ui.log`, se la interfaco estas implikita.

Minimuma projekto (`*.voltaris`), kiu montras la problemon, estas la plej utila raporto.

## Sendi ŝanĝon

1. Forku la deponejon kaj kreu branĉon.
2. Tenu la ŝanĝon fokusita. Aldonu teston por cimripeto aŭ nova regulo; la Rust-kestoj kaj la
   interfaco havas unuopajn testojn (`cargo test`, `deno task test`).
3. Rulu la samajn kontrolojn kiel CI (vidu [README](README.eo.md#testoj-kaj-kontroloj)):

   ```sh
   VOLTARIS_SKIP_FRONTEND=1 cargo fmt --all --check
   VOLTARIS_SKIP_FRONTEND=1 cargo clippy --workspace --all-targets -- -D warnings
   VOLTARIS_SKIP_FRONTEND=1 cargo test --workspace
   deno task typecheck
   deno task test
   ```

4. Se vi ŝanĝis `ui/`, rekonstruu ĝin (`deno task build` aŭ `npm run build`): `ui/dist` kuŝas en la
   deponejo, por ke la aplikaĵo konstruiĝu sen JavaScript-iloj.
5. Malfermu pull request kun mallonga priskribo de la problemo kaj la solvo.

Kontribuante, vi konsentas, ke via kontribuo estas licencita laŭ MIT (vidu [LICENSE](LICENSE)).
