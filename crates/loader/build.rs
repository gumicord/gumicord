#[path = "winres.rs"] mod winres;

fn main() {
   winres::embed(
      winres::Kind::Dll,
      "phoenix.dll",
      "Gumicord runtime for Discord Phoenix",
      None,
   );
}
