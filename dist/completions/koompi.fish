# fish completion for koompi
# Generated for koompi 0.1.0

# Disable file completions by default
complete -c koompi -f

# Helper: detect whether a subcommand has been given
function __koompi_no_subcommand
    set -l cmd (commandline -opc)
    for c in install i remove r update u search s info list ls clean orphan \
             server serve download bench ask chat sys config \
             backup monitor mon net dev
        if contains -- $c $cmd[2..]
            return 1
        end
    end
    return 0
end

function __koompi_using_subcommand
    set -l cmd (commandline -opc)
    contains -- $argv[1] $cmd[2..]
end

function __koompi_installed_packages
    if command -sq pacman
        pacman -Qq 2>/dev/null
    end
end

function __koompi_available_packages
    if command -sq pacman
        pacman -Ssq (commandline -ct) 2>/dev/null | head -50
    end
end

# ─── Global options ──────────────────────────────────────────────────────────
complete -c koompi -n __koompi_no_subcommand -l log-level -d 'Set log level' -xa 'trace debug info warn error'
complete -c koompi -n __koompi_no_subcommand -l version -d 'Print version information'
complete -c koompi -n __koompi_no_subcommand -s h -l help -d 'Print help information'

# ─── Top-level subcommands ───────────────────────────────────────────────────
complete -c koompi -n __koompi_no_subcommand -a install -d 'Install packages (pacman -S)'
complete -c koompi -n __koompi_no_subcommand -a remove -d 'Remove packages (pacman -R)'
complete -c koompi -n __koompi_no_subcommand -a update -d 'Update system or packages (pacman -Syu)'
complete -c koompi -n __koompi_no_subcommand -a search -d 'Search packages or models'
complete -c koompi -n __koompi_no_subcommand -a info -d 'Show package or system info'
complete -c koompi -n __koompi_no_subcommand -a list -d 'List installed packages or models'
complete -c koompi -n __koompi_no_subcommand -a clean -d 'Clean package cache (pacman -Sc)'
complete -c koompi -n __koompi_no_subcommand -a orphan -d 'Find/remove orphan packages'
complete -c koompi -n __koompi_no_subcommand -a server -d 'Start AI inference server'
complete -c koompi -n __koompi_no_subcommand -a download -d 'Download an AI model'
complete -c koompi -n __koompi_no_subcommand -a bench -d 'Benchmark an AI model'
complete -c koompi -n __koompi_no_subcommand -a ask -d 'Ask the AI assistant'
complete -c koompi -n __koompi_no_subcommand -a chat -d 'Interactive AI chat session'
complete -c koompi -n __koompi_no_subcommand -a sys -d 'System utilities'
complete -c koompi -n __koompi_no_subcommand -a config -d 'Manage configuration'
complete -c koompi -n __koompi_no_subcommand -a backup -d 'System backup and restore'
complete -c koompi -n __koompi_no_subcommand -a monitor -d 'Real-time system monitoring'
complete -c koompi -n __koompi_no_subcommand -a net -d 'Network diagnostics'
complete -c koompi -n __koompi_no_subcommand -a dev -d 'Development environment tooling'

# ─── install ─────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand install; or __koompi_using_subcommand i' -l aur -d 'Install from AUR'
complete -c koompi -n '__koompi_using_subcommand install; or __koompi_using_subcommand i' -s v -l verbose -d 'Verbose output'
complete -c koompi -n '__koompi_using_subcommand install; or __koompi_using_subcommand i' -xa '(__koompi_available_packages)'

# ─── remove ──────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand remove; or __koompi_using_subcommand r' -l with-deps -d 'Remove with dependencies'
complete -c koompi -n '__koompi_using_subcommand remove; or __koompi_using_subcommand r' -l purge -d 'Remove config files too'
complete -c koompi -n '__koompi_using_subcommand remove; or __koompi_using_subcommand r' -xa '(__koompi_installed_packages)'

# ─── update ──────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand update; or __koompi_using_subcommand u' -l aur -d 'Include AUR packages'
complete -c koompi -n '__koompi_using_subcommand update; or __koompi_using_subcommand u' -l dry-run -d 'Show what would be updated'
complete -c koompi -n '__koompi_using_subcommand update; or __koompi_using_subcommand u' -xa '(__koompi_installed_packages)'

# ─── search ──────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand search; or __koompi_using_subcommand s' -l aur -d 'Search AUR only'
complete -c koompi -n '__koompi_using_subcommand search; or __koompi_using_subcommand s' -l all -d 'Search repos + AUR'
complete -c koompi -n '__koompi_using_subcommand search; or __koompi_using_subcommand s' -l models -d 'Search AI models'
complete -c koompi -n '__koompi_using_subcommand search; or __koompi_using_subcommand s' -s v -l verbose -d 'Detailed results'

# ─── info ────────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand info' -l installed -d 'Info for installed version'
complete -c koompi -n '__koompi_using_subcommand info' -l deps -d 'Show dependency tree'
complete -c koompi -n '__koompi_using_subcommand info' -l ai -d 'Show AI system info'
complete -c koompi -n '__koompi_using_subcommand info' -xa '(__koompi_installed_packages)'

# ─── list ────────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand list; or __koompi_using_subcommand ls' -l models -d 'List AI models'
complete -c koompi -n '__koompi_using_subcommand list; or __koompi_using_subcommand ls' -s v -l verbose -d 'Detailed info'
complete -c koompi -n '__koompi_using_subcommand list; or __koompi_using_subcommand ls' -l explicit -d 'Explicitly installed only'
complete -c koompi -n '__koompi_using_subcommand list; or __koompi_using_subcommand ls' -l size -d 'Sort by size'
complete -c koompi -n '__koompi_using_subcommand list; or __koompi_using_subcommand ls' -l export -d 'Export list to file' -rF

# ─── clean ───────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand clean' -l aggressive -d 'Aggressive clean'
complete -c koompi -n '__koompi_using_subcommand clean' -l dry-run -d 'Show what would be cleaned'

# ─── orphan ──────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand orphan' -l remove -d 'Remove orphan packages'
complete -c koompi -n '__koompi_using_subcommand orphan' -l confirm -d 'Confirm before removing'

# ─── server ──────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -s H -l host -d 'Host to bind' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -s p -l port -d 'Port to listen on' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -s c -l context-length -d 'Max context length' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -s t -l max-tokens -d 'Max tokens to generate' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -l temperature -d 'Sampling temperature' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -s b -l batch-size -d 'Max concurrent batches' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -l memory -d 'Memory limit (e.g., 8GB)' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -s k -l api-key -d 'API key for auth' -r
complete -c koompi -n '__koompi_using_subcommand server; or __koompi_using_subcommand serve' -s g -l gpu -d 'GPU utilization (0.0-1.0)' -r

# ─── download ────────────────────────────────────────────────────────────────
# No special completions; expects a HuggingFace model id

# ─── bench ───────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand bench' -l prompts -d 'Number of prompts to run' -r

# ─── ask ─────────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand ask' -s m -l model -d 'Model to use' -r
complete -c koompi -n '__koompi_using_subcommand ask' -l max-tokens -d 'Max tokens in response' -r
complete -c koompi -n '__koompi_using_subcommand ask' -l with-context -d 'Include system context'

# ─── chat ────────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand chat' -s m -l model -d 'Model to use' -r
complete -c koompi -n '__koompi_using_subcommand chat' -l system-prompt -d 'Override system prompt' -r

# ─── sys ─────────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand sys; and not __fish_seen_subcommand_from info health optimize disk memory' -a info -d 'Show system information'
complete -c koompi -n '__koompi_using_subcommand sys; and not __fish_seen_subcommand_from info health optimize disk memory' -a health -d 'Run system health check'
complete -c koompi -n '__koompi_using_subcommand sys; and not __fish_seen_subcommand_from info health optimize disk memory' -a optimize -d 'Show optimization tips'
complete -c koompi -n '__koompi_using_subcommand sys; and not __fish_seen_subcommand_from info health optimize disk memory' -a disk -d 'Disk usage analysis'
complete -c koompi -n '__koompi_using_subcommand sys; and not __fish_seen_subcommand_from info health optimize disk memory' -a memory -d 'Memory usage analysis'

# ─── config ──────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand config; and not __fish_seen_subcommand_from set get init' -a set -d 'Set a configuration value'
complete -c koompi -n '__koompi_using_subcommand config; and not __fish_seen_subcommand_from set get init' -a get -d 'Get a configuration value'
complete -c koompi -n '__koompi_using_subcommand config; and not __fish_seen_subcommand_from set get init' -a init -d 'Initialize configuration'

# ─── backup ──────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand backup; and not __fish_seen_subcommand_from create restore list diff' -a create -d 'Create a system backup'
complete -c koompi -n '__koompi_using_subcommand backup; and not __fish_seen_subcommand_from create restore list diff' -a restore -d 'Restore from a backup'
complete -c koompi -n '__koompi_using_subcommand backup; and not __fish_seen_subcommand_from create restore list diff' -a list -d 'List available backups'
complete -c koompi -n '__koompi_using_subcommand backup; and not __fish_seen_subcommand_from create restore list diff' -a diff -d 'Compare system with a backup'
# backup create options
complete -c koompi -n '__koompi_using_subcommand backup; and __fish_seen_subcommand_from create' -l name -d 'Backup name' -r
complete -c koompi -n '__koompi_using_subcommand backup; and __fish_seen_subcommand_from create' -l dots -d 'Include dotfiles'
complete -c koompi -n '__koompi_using_subcommand backup; and __fish_seen_subcommand_from create' -s v -l verbose -d 'Verbose output'
# backup restore options
complete -c koompi -n '__koompi_using_subcommand backup; and __fish_seen_subcommand_from restore' -l packages -d 'Restore packages only'
complete -c koompi -n '__koompi_using_subcommand backup; and __fish_seen_subcommand_from restore' -l config -d 'Restore config only'
complete -c koompi -n '__koompi_using_subcommand backup; and __fish_seen_subcommand_from restore' -l dots -d 'Restore dotfiles only'
complete -c koompi -n '__koompi_using_subcommand backup; and __fish_seen_subcommand_from restore' -l dry-run -d 'Show what would be restored'

# ─── monitor ─────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon; and not __fish_seen_subcommand_from dashboard cpu mem proc io' -a dashboard -d 'Live system dashboard'
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon; and not __fish_seen_subcommand_from dashboard cpu mem proc io' -a cpu -d 'Per-core CPU utilisation'
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon; and not __fish_seen_subcommand_from dashboard cpu mem proc io' -a mem -d 'Memory and swap usage'
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon; and not __fish_seen_subcommand_from dashboard cpu mem proc io' -a proc -d 'Top processes'
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon; and not __fish_seen_subcommand_from dashboard cpu mem proc io' -a io -d 'Disk I/O statistics'
# monitor common options
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon' -l interval -d 'Refresh interval (ms)' -r
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon' -l count -d 'Number of refresh cycles' -r
# monitor proc options
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon; and __fish_seen_subcommand_from proc' -l mem -d 'Sort by memory'
complete -c koompi -n '__koompi_using_subcommand monitor; or __koompi_using_subcommand mon; and __fish_seen_subcommand_from proc' -s n -d 'Number of processes' -r

# ─── net ─────────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand net; and not __fish_seen_subcommand_from status ping dns ports speed trace' -a status -d 'Network interface status'
complete -c koompi -n '__koompi_using_subcommand net; and not __fish_seen_subcommand_from status ping dns ports speed trace' -a ping -d 'Ping a host'
complete -c koompi -n '__koompi_using_subcommand net; and not __fish_seen_subcommand_from status ping dns ports speed trace' -a dns -d 'DNS lookup'
complete -c koompi -n '__koompi_using_subcommand net; and not __fish_seen_subcommand_from status ping dns ports speed trace' -a ports -d 'Show open ports'
complete -c koompi -n '__koompi_using_subcommand net; and not __fish_seen_subcommand_from status ping dns ports speed trace' -a speed -d 'Speed test'
complete -c koompi -n '__koompi_using_subcommand net; and not __fish_seen_subcommand_from status ping dns ports speed trace' -a trace -d 'Traceroute'
# net ping options
complete -c koompi -n '__koompi_using_subcommand net; and __fish_seen_subcommand_from ping' -s c -d 'Number of packets' -r
# net dns options
complete -c koompi -n '__koompi_using_subcommand net; and __fish_seen_subcommand_from dns' -s v -l verbose -d 'Detailed DNS info'
# net ports options
complete -c koompi -n '__koompi_using_subcommand net; and __fish_seen_subcommand_from ports' -s a -l all -d 'Show all ports'
# net trace options
complete -c koompi -n '__koompi_using_subcommand net; and __fish_seen_subcommand_from trace' -l max-hops -d 'Maximum hops' -r

# ─── dev ─────────────────────────────────────────────────────────────────────
complete -c koompi -n '__koompi_using_subcommand dev; and not __fish_seen_subcommand_from env clean deps init' -a env -d 'Show development tools'
complete -c koompi -n '__koompi_using_subcommand dev; and not __fish_seen_subcommand_from env clean deps init' -a clean -d 'Remove build artifacts'
complete -c koompi -n '__koompi_using_subcommand dev; and not __fish_seen_subcommand_from env clean deps init' -a deps -d 'Check/install dev packages'
complete -c koompi -n '__koompi_using_subcommand dev; and not __fish_seen_subcommand_from env clean deps init' -a init -d 'Scaffold a new project'
# dev clean options
complete -c koompi -n '__koompi_using_subcommand dev; and __fish_seen_subcommand_from clean' -l dry-run -d 'Show what would be cleaned'
complete -c koompi -n '__koompi_using_subcommand dev; and __fish_seen_subcommand_from clean' -s v -l verbose -d 'Verbose output'
# dev deps options
complete -c koompi -n '__koompi_using_subcommand dev; and __fish_seen_subcommand_from deps' -l install -d 'Install missing packages'
# dev init templates
complete -c koompi -n '__koompi_using_subcommand dev; and __fish_seen_subcommand_from init' -a 'rust python node c cpp go' -d 'Project template'
