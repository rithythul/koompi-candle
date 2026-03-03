# bash completion for koompi -*- shell-script -*-
# Generated for koompi 0.1.0

_koompi() {
    local cur prev words cword
    _init_completion -s || return

    local commands="install remove update search info list clean orphan
                    server download bench ask chat sys config
                    backup monitor net dev"

    local sys_commands="info health optimize disk memory"
    local config_commands="set get init"
    local backup_commands="create restore list diff"
    local monitor_commands="dashboard cpu mem proc io"
    local net_commands="status ping dns ports speed trace"
    local dev_commands="env clean deps init"

    # Determine if we are completing a subcommand or an option
    case "${words[1]}" in
        install|i)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "--aur --verbose -v --help -h" -- "$cur") )
                    return
                    ;;
            esac
            # Package name completion via pacman
            if command -v pacman &>/dev/null; then
                COMPREPLY=( $(compgen -W "$(pacman -Ssq "$cur" 2>/dev/null | head -50)" -- "$cur") )
            fi
            return
            ;;
        remove|r)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "--with-deps --purge --help -h" -- "$cur") )
                    return
                    ;;
            esac
            # Complete with installed packages
            if command -v pacman &>/dev/null; then
                COMPREPLY=( $(compgen -W "$(pacman -Qq 2>/dev/null | head -100)" -- "$cur") )
            fi
            return
            ;;
        update|u)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "--aur --dry-run --help -h" -- "$cur") )
                    return
                    ;;
            esac
            # Complete with installed packages
            if command -v pacman &>/dev/null; then
                COMPREPLY=( $(compgen -W "$(pacman -Qq 2>/dev/null | head -100)" -- "$cur") )
            fi
            return
            ;;
        search|s)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "--aur --all --models --verbose -v --help -h" -- "$cur") )
                    return
                    ;;
            esac
            return
            ;;
        info)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "--installed --deps --ai --help -h" -- "$cur") )
                    return
                    ;;
            esac
            if command -v pacman &>/dev/null; then
                COMPREPLY=( $(compgen -W "$(pacman -Qq 2>/dev/null | head -100)" -- "$cur") )
            fi
            return
            ;;
        list|ls)
            COMPREPLY=( $(compgen -W "--models --verbose -v --explicit --size --export --help -h" -- "$cur") )
            return
            ;;
        clean)
            COMPREPLY=( $(compgen -W "--aggressive --dry-run --help -h" -- "$cur") )
            return
            ;;
        orphan)
            COMPREPLY=( $(compgen -W "--remove --confirm --help -h" -- "$cur") )
            return
            ;;
        server|serve)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "-H --host -p --port -c --context-length -t --max-tokens --temperature -b --batch-size --memory -k --api-key -g --gpu --help -h" -- "$cur") )
                    return
                    ;;
            esac
            return
            ;;
        download)
            return
            ;;
        bench)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "--prompts --help -h" -- "$cur") )
                    return
                    ;;
            esac
            return
            ;;
        ask)
            case "$cur" in
                -*)
                    COMPREPLY=( $(compgen -W "-m --model --max-tokens --with-context --help -h" -- "$cur") )
                    return
                    ;;
            esac
            return
            ;;
        chat)
            COMPREPLY=( $(compgen -W "-m --model --system-prompt --help -h" -- "$cur") )
            return
            ;;
        sys)
            if [[ ${cword} -eq 2 ]]; then
                COMPREPLY=( $(compgen -W "$sys_commands" -- "$cur") )
            else
                COMPREPLY=( $(compgen -W "--help -h" -- "$cur") )
            fi
            return
            ;;
        config)
            if [[ ${cword} -eq 2 ]]; then
                COMPREPLY=( $(compgen -W "$config_commands" -- "$cur") )
            else
                COMPREPLY=( $(compgen -W "--help -h" -- "$cur") )
            fi
            return
            ;;
        backup)
            if [[ ${cword} -eq 2 ]]; then
                COMPREPLY=( $(compgen -W "$backup_commands" -- "$cur") )
            else
                case "${words[2]}" in
                    create)
                        COMPREPLY=( $(compgen -W "--name --dots --verbose -v --help -h" -- "$cur") )
                        ;;
                    restore)
                        COMPREPLY=( $(compgen -W "--packages --config --dots --dry-run --help -h" -- "$cur") )
                        ;;
                    list)
                        COMPREPLY=( $(compgen -W "--verbose -v --help -h" -- "$cur") )
                        ;;
                    diff)
                        COMPREPLY=( $(compgen -W "--help -h" -- "$cur") )
                        ;;
                esac
            fi
            return
            ;;
        monitor|mon)
            if [[ ${cword} -eq 2 ]]; then
                COMPREPLY=( $(compgen -W "$monitor_commands" -- "$cur") )
            else
                case "${words[2]}" in
                    proc)
                        COMPREPLY=( $(compgen -W "--mem -n --interval --count --help -h" -- "$cur") )
                        ;;
                    *)
                        COMPREPLY=( $(compgen -W "--interval --count --help -h" -- "$cur") )
                        ;;
                esac
            fi
            return
            ;;
        net)
            if [[ ${cword} -eq 2 ]]; then
                COMPREPLY=( $(compgen -W "$net_commands" -- "$cur") )
            else
                case "${words[2]}" in
                    ping)
                        COMPREPLY=( $(compgen -W "-c --help -h" -- "$cur") )
                        ;;
                    dns)
                        COMPREPLY=( $(compgen -W "--verbose -v --help -h" -- "$cur") )
                        ;;
                    ports)
                        COMPREPLY=( $(compgen -W "--all -a --help -h" -- "$cur") )
                        ;;
                    trace)
                        COMPREPLY=( $(compgen -W "--max-hops --help -h" -- "$cur") )
                        ;;
                    *)
                        COMPREPLY=( $(compgen -W "--help -h" -- "$cur") )
                        ;;
                esac
            fi
            return
            ;;
        dev)
            if [[ ${cword} -eq 2 ]]; then
                COMPREPLY=( $(compgen -W "$dev_commands" -- "$cur") )
            else
                case "${words[2]}" in
                    clean)
                        COMPREPLY=( $(compgen -W "--dry-run --verbose -v --help -h" -- "$cur") )
                        ;;
                    deps)
                        COMPREPLY=( $(compgen -W "--install --help -h" -- "$cur") )
                        ;;
                    init)
                        if [[ ${cword} -eq 3 ]]; then
                            COMPREPLY=( $(compgen -W "rust python node c cpp go" -- "$cur") )
                        fi
                        ;;
                    *)
                        COMPREPLY=( $(compgen -W "--help -h" -- "$cur") )
                        ;;
                esac
            fi
            return
            ;;
    esac

    # Top-level completion
    case "$cur" in
        -*)
            COMPREPLY=( $(compgen -W "--log-level --version --help -h" -- "$cur") )
            ;;
        *)
            COMPREPLY=( $(compgen -W "$commands" -- "$cur") )
            ;;
    esac
} && complete -F _koompi koompi
