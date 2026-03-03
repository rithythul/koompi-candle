#compdef koompi
# zsh completion for koompi
# Generated for koompi 0.1.0

_koompi_packages_installed() {
    local -a pkgs
    if (( $+commands[pacman] )); then
        pkgs=( ${(f)"$(pacman -Qq 2>/dev/null)"} )
        _describe -t packages 'installed packages' pkgs
    fi
}

_koompi_packages_available() {
    local -a pkgs
    if (( $+commands[pacman] )); then
        pkgs=( ${(f)"$(pacman -Ssq "$words[$CURRENT]" 2>/dev/null | head -50)"} )
        _describe -t packages 'available packages' pkgs
    fi
}

_koompi() {
    local -a commands
    commands=(
        'install:Install packages (pacman -S)'
        'remove:Remove packages (pacman -R)'
        'update:Update system or specific packages (pacman -Syu)'
        'search:Search packages or models'
        'info:Show package or system info'
        'list:List installed packages or downloaded models'
        'clean:Clean package cache (pacman -Sc)'
        'orphan:Find/remove orphan packages (pacman -Qdt)'
        'server:Start AI inference server'
        'download:Download an AI model from HuggingFace'
        'bench:Benchmark an AI model'
        'ask:Ask the built-in AI assistant about Arch Linux'
        'chat:Start an interactive chat session with the AI assistant'
        'sys:System utilities (info, health, optimize, disk, memory)'
        'config:Manage koompi configuration'
        'backup:System backup and restore'
        'monitor:Real-time system monitoring'
        'net:Network diagnostics'
        'dev:Development environment tooling'
    )

    _arguments -C \
        '--log-level=[Set log level]:level:(trace debug info warn error)' \
        '--version[Print version information]' \
        '(-h --help)'{-h,--help}'[Print help information]' \
        '1:command:->command' \
        '*::arg:->args'

    case $state in
        command)
            _describe -t commands 'koompi command' commands
            ;;
        args)
            case $words[1] in
                install|i)
                    _arguments \
                        '--aur[Install from AUR]' \
                        '(-v --verbose)'{-v,--verbose}'[Show verbose installation details]' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '*:package:_koompi_packages_available'
                    ;;
                remove|r)
                    _arguments \
                        '--with-deps[Remove with dependencies (pacman -Rns)]' \
                        '--purge[Remove configuration files too]' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '*:package:_koompi_packages_installed'
                    ;;
                update|u)
                    _arguments \
                        '--aur[Include AUR packages in update]' \
                        '--dry-run[Show what would be updated]' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '*:package:_koompi_packages_installed'
                    ;;
                search|s)
                    _arguments \
                        '--aur[Search in AUR only]' \
                        '--all[Search official repos + AUR]' \
                        '--models[Search AI models instead of packages]' \
                        '(-v --verbose)'{-v,--verbose}'[Detailed search results]' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:query:'
                    ;;
                info)
                    _arguments \
                        '--installed[Show info for installed version]' \
                        '--deps[Show dependency tree]' \
                        '--ai[Show AI system info (GPU, memory, features)]' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:package:_koompi_packages_installed'
                    ;;
                list|ls)
                    _arguments \
                        '--models[List AI models instead of packages]' \
                        '(-v --verbose)'{-v,--verbose}'[Show detailed info]' \
                        '--explicit[List only explicitly installed packages]' \
                        '--size[Sort by installed size]' \
                        '--export=[Export package list to file]:file:_files' \
                        '(-h --help)'{-h,--help}'[Print help]'
                    ;;
                clean)
                    _arguments \
                        '--aggressive[Aggressive clean (keep only current)]' \
                        '--dry-run[Show what would be cleaned]' \
                        '(-h --help)'{-h,--help}'[Print help]'
                    ;;
                orphan)
                    _arguments \
                        '--remove[Remove orphan packages]' \
                        '--confirm[Confirm before removing]' \
                        '(-h --help)'{-h,--help}'[Print help]'
                    ;;
                server|serve)
                    _arguments \
                        '(-H --host)'{-H,--host}'=[Host to bind server]:host:' \
                        '(-p --port)'{-p,--port}'=[Port to listen on]:port:' \
                        '(-c --context-length)'{-c,--context-length}'=[Maximum context length]:length:' \
                        '(-t --max-tokens)'{-t,--max-tokens}'=[Maximum tokens to generate]:tokens:' \
                        '--temperature=[Sampling temperature]:temperature:' \
                        '(-b --batch-size)'{-b,--batch-size}'=[Maximum concurrent batches]:size:' \
                        '--memory=[Memory limit (e.g., 8GB)]:memory:' \
                        '(-k --api-key)'{-k,--api-key}'=[API key for authentication]:key:' \
                        '(-g --gpu)'{-g,--gpu}'=[GPU utilization (0.0-1.0)]:utilization:' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:model:'
                    ;;
                download)
                    _arguments \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:model:'
                    ;;
                bench)
                    _arguments \
                        '--prompts=[Number of prompts to run]:count:' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:model:'
                    ;;
                ask)
                    _arguments \
                        '(-m --model)'{-m,--model}'=[Model to use]:model:' \
                        '--max-tokens=[Maximum tokens in response]:tokens:' \
                        '--with-context[Include live system context]' \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '*:question:'
                    ;;
                chat)
                    _arguments \
                        '(-m --model)'{-m,--model}'=[Model to use]:model:' \
                        '--system-prompt=[System prompt override]:prompt:' \
                        '(-h --help)'{-h,--help}'[Print help]'
                    ;;
                sys)
                    local -a sys_commands
                    sys_commands=(
                        'info:Show system information'
                        'health:Run system health check'
                        'optimize:Show optimization tips'
                        'disk:Disk usage analysis'
                        'memory:Memory usage analysis'
                    )
                    _describe -t commands 'sys subcommand' sys_commands
                    ;;
                config)
                    local -a config_commands
                    config_commands=(
                        'set:Set a configuration value'
                        'get:Get a configuration value'
                        'init:Initialize koompi configuration'
                    )
                    _describe -t commands 'config subcommand' config_commands
                    ;;
                backup)
                    local -a backup_commands
                    backup_commands=(
                        'create:Create a system backup snapshot'
                        'restore:Restore from a previous backup'
                        'list:List available backups'
                        'diff:Compare current system with a backup'
                    )
                    _arguments -C \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:subcommand:->backup_sub'
                    case $state in
                        backup_sub)
                            _describe -t commands 'backup subcommand' backup_commands
                            ;;
                    esac
                    ;;
                monitor|mon)
                    local -a monitor_commands
                    monitor_commands=(
                        'dashboard:Live dashboard (CPU, memory, processes)'
                        'cpu:Per-core CPU utilisation'
                        'mem:Memory and swap usage'
                        'proc:Top processes by resource usage'
                        'io:Disk I/O statistics'
                    )
                    _arguments -C \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:subcommand:->monitor_sub'
                    case $state in
                        monitor_sub)
                            _describe -t commands 'monitor subcommand' monitor_commands
                            ;;
                    esac
                    ;;
                net)
                    local -a net_commands
                    net_commands=(
                        'status:Show network interfaces and connectivity'
                        'ping:Ping a host'
                        'dns:DNS lookup'
                        'ports:Show open/listening ports'
                        'speed:Download speed test'
                        'trace:Traceroute to a host'
                    )
                    _arguments -C \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:subcommand:->net_sub'
                    case $state in
                        net_sub)
                            _describe -t commands 'net subcommand' net_commands
                            ;;
                    esac
                    ;;
                dev)
                    local -a dev_commands
                    dev_commands=(
                        'env:Show detected development tools'
                        'clean:Remove build artifacts'
                        'deps:Check or install dev packages'
                        'init:Scaffold a new project from template'
                    )
                    _arguments -C \
                        '(-h --help)'{-h,--help}'[Print help]' \
                        '1:subcommand:->dev_sub'
                    case $state in
                        dev_sub)
                            _describe -t commands 'dev subcommand' dev_commands
                            ;;
                    esac
                    ;;
            esac
            ;;
    esac
}

_koompi "$@"
