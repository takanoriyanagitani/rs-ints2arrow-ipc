use std::io;
use std::process::ExitCode;

use rs_ints2arrow_ipc::SimpleConfig;

use rs_ints2arrow_ipc::INTS_PER_BAT_DEFAULT;

fn io_envkey2val(key: &'static str) -> impl FnOnce() -> Result<String, io::Error> {
    move || Ok(std::env::var(key).unwrap_or_default())
}

fn string2u16(s: String) -> Result<u16, io::Error> {
    str::parse(&s).map_err(io::Error::other)
}

fn string2bool(s: String) -> Result<bool, io::Error> {
    str::parse(&s).map_err(io::Error::other)
}

fn io_bind<F, G, T, U, E>(impure: F, mapper: G) -> impl FnOnce() -> Result<U, E>
where
    F: FnOnce() -> Result<T, E>,
    G: Fn(T) -> Result<U, E>,
{
    move || {
        let t: T = impure()?;
        mapper(t)
    }
}

fn io_ints_per_bat() -> impl FnOnce() -> Result<u16, io::Error> {
    io_bind(io_envkey2val("ENV_INTS_PER_BAT"), string2u16)
}

fn io_enable_lz4() -> impl FnOnce() -> Result<bool, io::Error> {
    io_bind(io_envkey2val("ENV_ENABLE_LZ4"), string2bool)
}

fn io_config() -> impl FnOnce() -> Result<SimpleConfig, io::Error> {
    || {
        let ints_per_bat: u16 = io_ints_per_bat()().unwrap_or(INTS_PER_BAT_DEFAULT);
        let enable_lz4: bool = io_enable_lz4()()?;

        let cfg: SimpleConfig = SimpleConfig::default()
            .with_ints_per_bat(ints_per_bat)
            .with_enable_lz4(enable_lz4);
        Ok(cfg)
    }
}

fn io_main() -> impl FnOnce() -> Result<(), io::Error> {
    || {
        let cfg: SimpleConfig = io_config()()?;
        cfg.stdin2ints2ipc2stdout()
    }
}

fn sub() -> Result<(), io::Error> {
    io_main()()
}

fn main() -> ExitCode {
    sub().map(|_| ExitCode::SUCCESS).unwrap_or_else(|e| {
        eprintln!("{e}");

        let ints_per_bat: u16 = io_ints_per_bat()().unwrap_or(INTS_PER_BAT_DEFAULT);
        let enable_lz4: Option<bool> = io_enable_lz4()().ok();
        let senable_lz4: String = match enable_lz4 {
            Some(b) => format!("{b}"),
            None => "N/A".into(),
        };

        eprintln!("ENV_INTS_PER_BAT: {ints_per_bat}");
        eprintln!("ENV_ENABLE_LZ4: {senable_lz4}");

        ExitCode::FAILURE
    })
}
