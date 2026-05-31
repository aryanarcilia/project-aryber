#!/bin/bash
# cleanup.sh — Interactive storage cleanup tool
# Usage: ./cleanup.sh [directory]

# ── Colors ──────────────────────────────────────────────
RST="\033[0m";    BOLD="\033[1m"
RED="\033[31m";   GRN="\033[32m";  YLW="\033[33m"
CYN="\033[36m";   GRY="\033[90m";  WHT="\033[97m"
CUR_BG="\033[44m\033[97m"   # cursor: blue bg + white text
SEL_BG="\033[48;5;22m"      # selected: dark green bg

# ── Patterns to scan ────────────────────────────────────
PATTERNS=(
    "node_modules"
    ".DS_Store"
    "build"
    "dist"
    ".cache"
    ".gradle"
    ".dart_tool"
    "__pycache__"
    ".pytest_cache"
    ".next"
    ".nuxt"
    ".parcel-cache"
    "vendor"
    "Pods"
    ".idea"
    ".flutter-plugins"
    ".flutter-plugins-dependencies"
    "*.log"
    "*.tmp"
)

# ── State ───────────────────────────────────────────────
TARGET_DIR="${1:-.}"
TARGET_DIR="$(realpath "$TARGET_DIR")"

PATHS=(); SIZES=(); TYPES=(); SEL=()
CUR=0; SCROLL=0; TOTAL=0

# ── Scan ────────────────────────────────────────────────
do_scan() {
    PATHS=(); SIZES=(); TYPES=(); SEL=()

    printf "\n  %bScanning:%b %s\n\n" "$BOLD$CYN" "$RST" "$TARGET_DIR"

    local tmp; tmp=$(mktemp)
    local SP=('/' '-' '\' '|'); local si=0

    for pat in "${PATTERNS[@]}"; do
        printf "\r  %b%s%b  Searching: %-35s" "$BOLD$CYN" "${SP[$si]}" "$RST" "$pat"
        si=$(( (si + 1) % 4 ))

        if [[ "$pat" == "node_modules" ]] || [[ "$pat" == ".git" ]]; then
            find "$TARGET_DIR" -name "$pat" -prune -print 2>/dev/null >> "$tmp"
        else
            find "$TARGET_DIR" \( -name "node_modules" -o -name ".git" \) -prune \
                -o -name "$pat" -print 2>/dev/null >> "$tmp"
        fi
    done
    printf "\r  %-60s\n" ""

    local -a up=()
    while IFS= read -r line; do
        [[ -n "$line" ]] && up+=("$line")
    done < <(sort -u "$tmp")
    rm -f "$tmp"

    local n="${#up[@]}"
    if [[ $n -eq 0 ]]; then
        printf "\n  %bNothing to clean! This directory is already tidy.%b\n\n" "$BOLD$GRN" "$RST"
        TOTAL=0
        printf "  Press any key..."
        IFS= read -rsn1
        return
    fi

    printf "  Found %b%d items%b — calculating sizes...\n" "$BOLD$YLW" "$n" "$RST"
    printf "\n\n"  # 2 placeholder lines for progress

    local c=0
    for path in "${up[@]}"; do
        [[ -z "$path" ]] || [[ ! -e "$path" ]] && continue
        (( c++ ))

        # Progress bar
        local bw=35 bar="" ei
        local fill=$(( c * bw / n ))
        local empty=$(( bw - fill ))
        for (( ei=0; ei<fill;  ei++ )); do bar+="#"; done
        for (( ei=0; ei<empty; ei++ )); do bar+="."; done

        local rel="${path#"$TARGET_DIR/"}"
        [[ -z "$rel" ]] && rel="."
        if (( ${#rel} > 45 )); then rel="...${rel: -42}"; fi

        printf "\033[2A\r  %b[%s]%b %d/%d\n  %b%-47s%b\033[K\n" \
            "$GRN" "$bar" "$RST" "$c" "$n" \
            "$GRY" "$rel" "$RST"

        local sz; sz=$(du -sh "$path" 2>/dev/null | cut -f1)
        [[ -z "$sz" ]] && sz="?"
        local t="file"; [[ -d "$path" ]] && t="dir"

        PATHS+=("$path"); SIZES+=("$sz"); TYPES+=("$t"); SEL+=(0)
    done

    TOTAL=${#PATHS[@]}
    printf "\n  %bDone! %d items ready.%b  Press any key to continue...\n" \
        "$BOLD$GRN" "$TOTAL" "$RST"
    IFS= read -rsn1
}

# ── Draw UI ─────────────────────────────────────────────
draw() {
    local rows cols
    rows=$(tput lines); cols=$(tput cols)
    local list_h=$(( rows - 5 ))
    [[ $list_h -lt 1 ]] && list_h=1

    # Adjust scroll to keep cursor visible
    (( CUR < SCROLL )) && SCROLL=$CUR
    (( CUR >= SCROLL + list_h )) && SCROLL=$(( CUR - list_h + 1 ))

    # ── Header (row 0-1) ──
    tput cup 0 0
    local hdr="  Storage Cleanup  |  $TARGET_DIR"
    if (( ${#hdr} > cols - 1 )); then hdr="${hdr:0:$((cols-4))}..."; fi
    printf "%b%s%b" "$BOLD$CYN" "$hdr" "$RST"
    tput el; printf "\n"

    printf "  %b↑↓%b move   %b(space)%b select   %b(a)%b all   %b(d)%b none   %b(enter)%b delete   %b(r)%b rescan   %b(q)%b quit" \
        "$BOLD" "$RST"  "$BOLD" "$RST"  "$BOLD" "$RST"  "$BOLD" "$RST"  "$BOLD" "$RST"  "$BOLD" "$RST"  "$BOLD" "$RST"
    tput el; printf "\n"

    # ── Separator ──
    tput cup 2 0
    printf "%b" "$GRY"
    printf "%.0s─" $(seq 1 "$cols")
    printf "%b" "$RST"
    tput el; printf "\n"

    # ── List (row 3 … rows-3) ──
    local i
    for (( i=0; i<list_h; i++ )); do
        tput cup $(( i + 3 )) 0
        local idx=$(( SCROLL + i ))

        if (( idx >= TOTAL )); then
            tput el; continue
        fi

        local path="${PATHS[$idx]}"
        local size="${SIZES[$idx]}"
        local type="${TYPES[$idx]}"
        local sel="${SEL[$idx]}"

        local rel="${path#"$TARGET_DIR/"}"
        [[ -z "$rel" ]] && rel="."

        local chk="[ ]"; [[ "$sel" == "1" ]] && chk="[*]"
        local tag="FILE"; [[ "$type" == "dir" ]] && tag=" DIR"

        local maxl=$(( cols - 20 ))
        [[ $maxl -lt 5 ]] && maxl=5
        if (( ${#rel} > maxl )); then rel="...${rel: -$((maxl-3))}"; fi

        if (( idx == CUR )); then
            printf "%b > %s %s  %-*s  %8s %b" \
                "$CUR_BG" "$chk" "$tag" "$maxl" "$rel" "$size" "$RST"
        elif [[ "$sel" == "1" ]]; then
            printf "%b   %s %s  %-*s  %8s %b" \
                "$SEL_BG" "$chk" "$tag" "$maxl" "$rel" "$size" "$RST"
        else
            printf "   %s %b%s%b  %-*s  %b%8s%b" \
                "$chk" "$CYN" "$tag" "$RST" "$maxl" "$rel" "$YLW" "$size" "$RST"
        fi
        tput el
    done

    # ── Footer ──
    local sc=0
    for s in "${SEL[@]}"; do [[ "$s" == "1" ]] && (( sc++ )); done

    tput cup $(( rows - 2 )) 0
    printf "%b" "$GRY"
    printf "%.0s─" $(seq 1 "$cols")
    printf "%b" "$RST"
    tput el; printf "\n"

    tput cup $(( rows - 1 )) 0
    printf "  Selected: %b%d / %d items%b" "$BOLD$GRN" "$sc" "$TOTAL" "$RST"
    if (( TOTAL > list_h )); then
        local end=$(( SCROLL + list_h < TOTAL ? SCROLL + list_h : TOTAL ))
        printf "   %b[showing %d–%d of %d]%b" "$GRY" "$(( SCROLL+1 ))" "$end" "$TOTAL" "$RST"
    fi
    tput el
}

# ── Delete selected ─────────────────────────────────────
do_delete() {
    local sc=0
    for s in "${SEL[@]}"; do [[ "$s" == "1" ]] && (( sc++ )); done
    [[ $sc -eq 0 ]] && return

    # Confirm
    stty sane 2>/dev/null
    tput rmcup
    printf "\n"
    printf "  %bAbout to delete %d items. Continue? [y/N]%b  " \
        "$BOLD$RED" "$sc" "$RST"
    IFS= read -rsn1 ans
    printf "\n"

    local ans_lower; ans_lower=$(printf '%s' "$ans" | tr '[:upper:]' '[:lower:]')
    if [[ "$ans_lower" != "y" ]]; then
        printf "  Cancelled.\n"
        sleep 0.5
        tput smcup
        stty raw -echo 2>/dev/null
        clear; draw
        return
    fi

    printf "\n  %bDeleting...%b\n\n" "$BOLD$RED" "$RST"

    local deleted=0 failed=0 i
    for (( i=0; i<TOTAL; i++ )); do
        [[ "${SEL[$i]}" != "1" ]] && continue
        local path="${PATHS[$i]}"
        local size="${SIZES[$i]}"
        local rel="${path#"$TARGET_DIR/"}"
        [[ -z "$rel" ]] && rel="."

        if [[ -e "$path" ]]; then
            if rm -rf "$path" 2>/dev/null; then
                printf "  %b[OK]%b  %s  %b(%s)%b\n" "$GRN$BOLD" "$RST" "$rel" "$GRY" "$size" "$RST"
                (( deleted++ ))
            else
                printf "  %b[!!]%b  %s  %b(permission denied)%b\n" "$RED$BOLD" "$RST" "$rel" "$GRY" "$RST"
                (( failed++ ))
            fi
        else
            printf "  %b[--]%b  %s  %b(already gone)%b\n" "$GRY$BOLD" "$RST" "$rel" "$GRY" "$RST"
            (( deleted++ ))
        fi
    done

    printf "\n  %b──────────────────────────────%b\n" "$GRY" "$RST"
    printf "  %bDeleted : %d items%b\n" "$BOLD$GRN" "$deleted" "$RST"
    [[ $failed -gt 0 ]] && \
        printf "  %bFailed  : %d items (try sudo)%b\n" "$BOLD$RED" "$failed" "$RST"
    printf "\n  Press any key to rescan...\n"
    IFS= read -rsn1

    tput smcup
    stty raw -echo 2>/dev/null
    do_scan
    CUR=0; SCROLL=0
    stty raw -echo 2>/dev/null
    clear; draw
}

# ── Main ────────────────────────────────────────────────
main() {
    if [[ ! -d "$TARGET_DIR" ]]; then
        printf "Error: Not a directory: %s\n" "$TARGET_DIR"
        exit 1
    fi

    local old_stty; old_stty=$(stty -g 2>/dev/null)
    trap 'tput cnorm; tput rmcup; stty "$old_stty" 2>/dev/null; printf "\n"; exit 0' EXIT INT TERM

    tput smcup
    tput civis

    # Scan in normal mode
    do_scan

    # Enter raw mode for TUI
    stty raw -echo 2>/dev/null
    CUR=0; SCROLL=0
    clear; draw

    # ── Event loop (inline key reading — no subshell) ──
    while true; do
        local rows; rows=$(tput lines)
        local list_h=$(( rows - 5 ))
        [[ $list_h -lt 1 ]] && list_h=1

        # Read first char
        local k1
        IFS= read -rsn1 k1

        if [[ "$k1" == $'\x1b' ]]; then
            # Escape sequence — read next 2 chars one at a time
            local k2="" k3=""
            IFS= read -rsn1 -t 1 k2 2>/dev/null || true
            IFS= read -rsn1 -t 1 k3 2>/dev/null || true

            if [[ "$k2" == '[' ]]; then
                case "$k3" in
                    'A')  # Up arrow
                        (( CUR > 0 )) && (( CUR-- )); draw ;;
                    'B')  # Down arrow
                        (( CUR < TOTAL - 1 )) && (( CUR++ )); draw ;;
                    '5')  # Page Up (~)
                        IFS= read -rsn1 -t 1 2>/dev/null || true
                        CUR=$(( CUR - list_h ))
                        (( CUR < 0 )) && CUR=0; draw ;;
                    '6')  # Page Down (~)
                        IFS= read -rsn1 -t 1 2>/dev/null || true
                        CUR=$(( CUR + list_h ))
                        (( CUR >= TOTAL )) && CUR=$(( TOTAL - 1 ))
                        (( CUR < 0 )) && CUR=0; draw ;;
                    'H')  CUR=0; SCROLL=0; draw ;;  # Home
                    'F')  (( TOTAL > 0 )) && CUR=$(( TOTAL - 1 )); draw ;;  # End
                esac
            elif [[ -z "$k2" ]]; then
                # Lone ESC = quit
                exit 0
            fi
            continue
        fi

        # Regular keys
        case "$k1" in
            ' ')
                if (( TOTAL > 0 )); then
                    [[ "${SEL[$CUR]}" == "1" ]] && SEL[$CUR]=0 || SEL[$CUR]=1
                    (( CUR < TOTAL - 1 )) && (( CUR++ ))
                    draw
                fi ;;

            $'\n'|$'\r'|'')
                do_delete ;;

            'j'|'J')
                (( CUR < TOTAL - 1 )) && (( CUR++ )); draw ;;

            'k'|'K')
                (( CUR > 0 )) && (( CUR-- )); draw ;;

            'a'|'A')
                for (( i=0; i<TOTAL; i++ )); do SEL[$i]=1; done; draw ;;

            'd'|'D')
                for (( i=0; i<TOTAL; i++ )); do SEL[$i]=0; done; draw ;;

            'r'|'R')
                stty sane 2>/dev/null
                tput rmcup
                do_scan
                tput smcup
                stty raw -echo 2>/dev/null
                CUR=0; SCROLL=0
                clear; draw ;;

            'q'|'Q')
                exit 0 ;;
        esac
    done
}

main "$@"
