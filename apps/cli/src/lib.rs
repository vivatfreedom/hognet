use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "hognet-cli", about = "Development CLI for HOGNET")]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Identity {
        #[command(subcommand)]
        command: IdentityCommand,
    },
    Relay {
        #[command(subcommand)]
        command: RelayCommand,
    },
}

#[derive(Debug, Subcommand)]
enum IdentityCommand {
    Generate,
}

#[derive(Debug, Subcommand)]
enum RelayCommand {
    List,
    Add { endpoint: Option<String> },
}

pub fn run_from<I, T>(args: I) -> Result<String, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let cli = Cli::try_parse_from(args)?;

    Ok(match cli.command {
        Commands::Identity {
            command: IdentityCommand::Generate,
        } => "identity generation is not implemented yet".to_owned(),
        Commands::Relay {
            command: RelayCommand::List,
        } => "relay listing is not implemented yet".to_owned(),
        Commands::Relay {
            command: RelayCommand::Add { endpoint },
        } => match endpoint {
            Some(endpoint) => format!("relay add is not implemented yet: {endpoint}"),
            None => "relay add is not implemented yet".to_owned(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::run_from;

    #[test]
    fn parses_identity_generate() {
        let output = run_from(["hognet-cli", "identity", "generate"]).expect("parse");

        assert_eq!(output, "identity generation is not implemented yet");
    }

    #[test]
    fn parses_relay_list() {
        let output = run_from(["hognet-cli", "relay", "list"]).expect("parse");

        assert_eq!(output, "relay listing is not implemented yet");
    }

    #[test]
    fn parses_relay_add_without_endpoint() {
        let output = run_from(["hognet-cli", "relay", "add"]).expect("parse");

        assert_eq!(output, "relay add is not implemented yet");
    }
}
