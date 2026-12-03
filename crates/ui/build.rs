fn main() {
    // The .slint files stay with the app in crates/app/ui; this crate only
    // compiles them. slint-build reruns this when any imported file changes.
    slint_build::compile_with_config(
        "../app/ui/main.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent-dark".into()),
    )
    .expect("compile default skin");
}
