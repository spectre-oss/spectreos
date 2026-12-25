package main

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

func installCompletion() error {
	home, err := os.UserHomeDir()
	if err != nil {
		return err
	}
	path := filepath.Join(home, ".bashrc")
	const line = `if [[ -x "$HOME/tasktree" ]]; then source <("$HOME/tasktree" bash-completion); fi`
	data, err := os.ReadFile(path)
	if err != nil && !os.IsNotExist(err) {
		return err
	}
	for _, existing := range strings.Split(string(data), "\n") {
		if strings.TrimSpace(existing) == line {
			fmt.Println("Tasktree completion is already enabled in", path)
			return nil
		}
	}
	file, err := os.OpenFile(path, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0600)
	if err != nil {
		return err
	}
	_, writeErr := fmt.Fprintln(file, "\n"+line)
	closeErr := file.Close()
	if writeErr != nil {
		return writeErr
	}
	if closeErr != nil {
		return closeErr
	}
	fmt.Println("Enabled Tasktree completion in", path)
	fmt.Println("Open a new Bash session or run: source ~/.bashrc")
	return nil
}

const completion = `_tasktree_complete() {
    local cur="${COMP_WORDS[COMP_CWORD]}" first="${COMP_WORDS[1]}"
    local commands="init tree list add new-task attach switch list-projects man skill-install-codex render bash-completion bash-completion-install"
    local candidate line
    if [[ ${COMP_WORDS[2]} == git ]]; then
        COMPREPLY=()
        if (( COMP_CWORD == 3 )); then
            mapfile -t COMPREPLY < <(compgen -W "init status remote commit log push fetch pull clone --help" -- "$cur")
        elif [[ $cur == -* ]]; then
            mapfile -t COMPREPLY < <(compgen -W "--help" -- "$cur")
        elif (( COMP_CWORD == 4 )) && [[ ${COMP_WORDS[3]} =~ ^(init|remote|clone)$ ]]; then
            mapfile -t COMPREPLY < <(compgen -d -- "$cur")
            compopt -o filenames
        fi
        return 0
    fi
    if [[ ${COMP_WORDS[2]} == guide || ${COMP_WORDS[2]} == description ]]; then
        COMPREPLY=()
        case "${COMP_WORDS[2]}:$COMP_CWORD:${COMP_WORDS[3]}:${COMP_WORDS[4]}" in
            guide:3:*)
                mapfile -t COMPREPLY < <(compgen -W "add list --help" -- "$cur")
                while IFS= read -r line; do
                    [[ $line == "$cur"* && $line != "No guides."* ]] && COMPREPLY+=("$(printf '%q' "$line")")
                done < <("${COMP_WORDS[0]}" "$first" guide list 2>/dev/null)
                return 0 ;;
            guide:4:add:*) return ;;
            guide:4:*) commands="update delete --help" ;;
            guide:5:add:*|guide:5:*:update|description:4:append:*) commands="--file --stdin --help" ;;
            description:3:*) commands="append --file --stdin --help" ;;
            guide:6:*|description:4:*|description:5:*)
                if [[ ${COMP_WORDS[COMP_CWORD-1]} == --file ]]; then
                    mapfile -t COMPREPLY < <(compgen -f -- "$cur")
                    compopt -o filenames
                fi
                return ;;
            *) return ;;
        esac
        mapfile -t COMPREPLY < <(compgen -W "$commands" -- "$cur")
        return
    fi
    if [[ ${COMP_WORDS[2]} == note ]]; then
        case "$COMP_CWORD:${COMP_WORDS[3]}:${COMP_WORDS[5]}" in
            3:*) COMPREPLY=(); mapfile -t COMPREPLY < <(compgen -W "list view update remove --file --stdin --help" -- "$cur"); return ;;
            4:--file:*|6:update:--file) COMPREPLY=(); mapfile -t COMPREPLY < <(compgen -f -- "$cur"); compopt -o filenames; return ;;
        esac
    fi
    local task_line='^[[:blank:]>]*([0-9]+)\. '
    COMPREPLY=()
    if [[ $cur == -* ]]; then
        commands="--help -h"
        if [[ $first == skill-install-codex ]]; then
            commands+=" --global"
        elif [[ $first == init || ${COMP_WORDS[2]} == init ]]; then
            commands+=" -drive-path --sigma-bin --sigma-responsible-alias"
        elif [[ ${COMP_WORDS[2]} == notification && ${COMP_WORDS[3]} == configure ]]; then
            commands+=" --sigma-bin --sigma-responsible-alias"
        elif [[ $first == add || ${COMP_WORDS[2]} == add ]]; then
            commands+=" --subtask"
        elif [[ $first == new-task || ${COMP_WORDS[2]} == new-task ]]; then
            commands+=" -title -description -parent -state -priority -print-id"
        elif [[ ${COMP_WORDS[2]} == details ]]; then
            commands+=" --json"
        elif [[ ${COMP_WORDS[3]} == delete ]]; then
            commands+=" --recursive"
        elif [[ ${COMP_WORDS[3]} == blockers ]]; then
            commands+=" --clear"
        elif [[ ${COMP_WORDS[3]} == note ]]; then
            commands+=" --file --stdin"
        elif [[ ${COMP_WORDS[2]} == edit ]]; then
            commands+=" -description"
        elif [[ ${COMP_WORDS[3]} == edit ]]; then
            commands+=" -title -description"
        elif [[ ${COMP_WORDS[3]} == new-task ]]; then
            commands+=" -title -description -state -priority -print-id"
        fi
    elif (( COMP_CWORD == 1 )); then
        commands+=" $("${COMP_WORDS[0]}" list-projects)"
    elif [[ $first == skill-install-codex && $COMP_CWORD == 2 ]]; then
        while IFS= read -r candidate; do COMPREPLY+=("$candidate"); done < <(compgen -d -- "$cur")
        compopt -o filenames
        return
    elif [[ ${COMP_WORDS[3]} == note && ( ( ${COMP_WORDS[4]} == --file && $COMP_CWORD == 5 ) || ( ${COMP_WORDS[4]} == update && ${COMP_WORDS[6]} == --file && $COMP_CWORD == 7 ) ) || $first == render && $COMP_CWORD == 2 || ( $first == attach && $COMP_CWORD -ge 3 ) || ( ${COMP_WORDS[2]} == attach && $COMP_CWORD -ge 3 ) || ( ( ${COMP_WORDS[2]} == attach || ${COMP_WORDS[3]} == attach || ${COMP_WORDS[3]} == related ) && $COMP_CWORD -ge 4 ) ]]; then
        while IFS= read -r candidate; do COMPREPLY+=("$candidate"); done < <(compgen -f -- "$cur")
        compopt -o filenames
        return
    elif (( COMP_CWORD == 5 )) && [[ ${COMP_WORDS[3]} == note && ${COMP_WORDS[4]} =~ ^(view|update|remove)$ ]]; then
        commands=""
        while IFS= read -r line; do
            if [[ $line =~ $task_line ]]; then
                commands+=" ${BASH_REMATCH[1]}"
            fi
        done < <("${COMP_WORDS[0]}" "$first" "${COMP_WORDS[2]}" note list 2>/dev/null)
    elif [[ ( $COMP_CWORD == 4 && ${COMP_WORDS[3]} == priority ) ||
          ( ( $first == new-task || ${COMP_WORDS[2]} == new-task || ${COMP_WORDS[3]} == new-task ) && ${COMP_WORDS[COMP_CWORD-1]} == -priority ) ]]; then
        commands="low normal high urgent"
    elif (( COMP_CWORD == 5 )) && [[ ${COMP_WORDS[3]} == objective && ${COMP_WORDS[4]} =~ ^[0-9]+$ ]]; then
        commands="pending in_progress blocked done delete"
    elif (( COMP_CWORD == 4 )) && [[ ${COMP_WORDS[3]} == objective ]]; then
        commands="list add"
        local objective_line='^([0-9]+)\. \['
        while IFS= read -r line; do
            if [[ $line =~ $objective_line ]]; then
                commands+=" ${BASH_REMATCH[1]}"
            fi
        done < <("${COMP_WORDS[0]}" "$first" "${COMP_WORDS[2]}" objective list 2>/dev/null)
    elif (( COMP_CWORD == 4 )) && [[ ${COMP_WORDS[3]} == note ]]; then
        commands="list view update remove --file --stdin"
    elif [[ ( $COMP_CWORD == 3 && ${COMP_WORDS[2]} == description ) || ( $COMP_CWORD == 4 && ${COMP_WORDS[3]} == description ) ]]; then
        commands="append"
    elif (( COMP_CWORD == 4 )) && [[ ${COMP_WORDS[2]} == notification && ${COMP_WORDS[3]} == webxdc ]]; then
        commands="start sync stop"
    elif (( COMP_CWORD == 3 )) && [[ ${COMP_WORDS[2]} == notification ]]; then
        commands="on off true false configure webxdc"
    elif [[ ( $COMP_CWORD == 3 && ${COMP_WORDS[2]} == state ) || ( $COMP_CWORD == 4 && ${COMP_WORDS[3]} == state ) ]]; then
        commands="pending in_progress done"
    elif (( COMP_CWORD == 3 )) && [[ ${COMP_WORDS[2]} =~ ^[0-9]+$ ]]; then
        commands="list attach related state new-task note edit move delete blockers description objective priority"
    elif (( COMP_CWORD == 2 )) && [[ " $commands " != *" $first "* ]]; then
        commands="init tree list add new-task attach note switch notification state description edit git guide details resume next"
    elif [[ ( $COMP_CWORD == 3 && ( ${COMP_WORDS[2]} == switch || ${COMP_WORDS[2]} == attach ) ) ||
            ( $COMP_CWORD -ge 4 && ( ${COMP_WORDS[3]} == blockers || ( $COMP_CWORD == 4 && ${COMP_WORDS[3]} == move ) ) ) ]]; then
        commands=""
    else
        return
    fi
    if [[ ( -z $commands && ${COMP_WORDS[3]} != note ) || $commands == *" resume next" ]]; then
        while IFS= read -r line; do
            if [[ $line =~ $task_line ]]; then
                commands+=" ${BASH_REMATCH[1]}"
            fi
        done < <("${COMP_WORDS[0]}" "$first" tree 2>/dev/null)
    fi
    while IFS= read -r candidate; do COMPREPLY+=("$candidate"); done < <(compgen -W "$commands" -- "$cur")
}
complete -F _tasktree_complete tasktree
complete -F _tasktree_complete "$HOME/tasktree"
`
