use clap::Parser;

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    out_dir: String,
}

fn main() {
    let args = Args::parse();

    test_config::gen_disk::run(&args.out_dir);
}
