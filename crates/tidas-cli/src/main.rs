mod args;
mod cmd;
mod context;
mod output;

use std::env;
use std::io::Write as _;
use std::process::ExitCode;

use args::{Cli, CliLogLevel, Commands};
use clap::error::ErrorKind;
use context::ExecutionContext;
use tidas_contracts::{ConfigSourceV1, ExitClass, OperationReportV1};

fn main() -> ExitCode {
    let cli = match Cli::try_parse_checked() {
        Ok(cli) => cli,
        Err(error) => return print_clap_error(&error),
    };

    if let Some(shell) = cli.completion {
        return match args::write_completion(shell, &mut std::io::stdout().lock()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("failed to write {shell} completion script: {error}");
                ExitCode::from(ExitClass::Io.code())
            }
        };
    }

    let execution = ExecutionContext::from_cli(&cli);
    let command = cli
        .command
        .clone()
        .expect("checked CLI always has a command unless completion was requested");
    let command_name = command.name();
    let report = match execution.install_cancellation_handler() {
        Ok(()) => dispatch(command, &execution),
        Err(error) => OperationReportV1::failed(
            command_name,
            ExitClass::Internal,
            "cancellation_handler_unavailable",
            format!("Failed to install the process cancellation handler: {error}"),
        ),
    }
    .with_invocation(execution.invocation.clone());

    let exit_class = report.exit_class;
    match output::render(&cli, &report) {
        Ok(()) => ExitCode::from(exit_class.code()),
        Err(error) => {
            eprintln!("tidas failed to render its report: {error}");
            ExitCode::from(ExitClass::Io.code())
        }
    }
}

fn print_clap_error(error: &clap::Error) -> ExitCode {
    let kind = error.kind();
    let is_usage_error = !matches!(kind, ErrorKind::DisplayHelp | ErrorKind::DisplayVersion);
    let code = if is_usage_error {
        ExitClass::Usage
    } else {
        ExitClass::Success
    };
    if let Err(print_error) = error.print() {
        eprintln!("failed to print CLI guidance: {print_error}");
        return ExitCode::from(ExitClass::Io.code());
    }
    if is_usage_error
        && args::targets_import_subcommand(env::args_os())
        && let Err(print_error) =
            writeln!(std::io::stderr().lock(), "\n{}", args::IMPORT_USAGE_HINT)
    {
        eprintln!("failed to print CLI guidance: {print_error}");
        return ExitCode::from(ExitClass::Io.code());
    }
    ExitCode::from(code.code())
}

fn dispatch(command: Commands, execution: &ExecutionContext) -> OperationReportV1 {
    let command_name = command.name();
    execution.log(
        CliLogLevel::Info,
        format!("command={} phase=started", command_name.as_str()),
    );
    execution.log(
        CliLogLevel::Debug,
        format!(
            "command={} memory_budget_bytes={} queue_capacity={} progress_enabled={}",
            command_name.as_str(),
            execution.invocation.memory_budget_bytes,
            execution.invocation.queue_capacity,
            execution.invocation.progress_enabled
        ),
    );
    execution.log(
        CliLogLevel::Trace,
        format!(
            "command={} config_source={:?} report_destination={:?}",
            command_name.as_str(),
            execution.invocation.config_source,
            execution.invocation.report_destination
        ),
    );

    let report = if execution.invocation.config_source != ConfigSourceV1::None {
        let path = execution
            .invocation
            .config_path
            .as_deref()
            .unwrap_or("<unspecified>");
        OperationReportV1::failed(
            command_name,
            ExitClass::Unavailable,
            "config_file_unsupported",
            format!(
                "Configuration file loading is not yet implemented for '{path}'. Pass options via CLI flags or TIDAS_* environment variables instead."
            ),
        )
    } else if execution.cancellation.is_cancelled() {
        OperationReportV1::cancelled(command_name)
    } else {
        match command {
            Commands::Convert(arguments) => cmd::convert::conversion_report(&arguments, execution),
            Commands::Import(arguments) => cmd::import::import_report(&arguments, execution),
            Commands::Export(arguments) => cmd::export::export_report(&arguments, execution),
            Commands::Validate(arguments) => {
                cmd::validate::validation_report(&arguments, execution)
            }
            Commands::Release(arguments) => cmd::release::release_report(&arguments, execution),
            Commands::Ruleset(arguments) => cmd::ruleset::ruleset_report(&arguments),
            Commands::Version => cmd::version::version_report(execution),
        }
    };

    execution.log(
        CliLogLevel::Info,
        format!(
            "command={} phase=completed exit_code={}",
            command_name.as_str(),
            report.exit_class.code()
        ),
    );
    if execution.log_enabled(CliLogLevel::Debug) {
        for diagnostic in &report.diagnostics {
            execution.log(
                CliLogLevel::Debug,
                format!(
                    "command={} diagnostic={}",
                    command_name.as_str(),
                    diagnostic.code
                ),
            );
        }
    }
    report
}
