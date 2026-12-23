# Nine flags take an optional value and only accept it with an equals sign, as
# `eza --absolute=on`. Offering those values after a space would build a
# command line the parser reads differently from what the user meant: the
# value lands as a path and the flag falls back to its default. fish has no
# equals-only completion, so gate the value lists on the token already
# carrying one; the bare flag is completed by a second, unconditional entry.
function __eza_value_follows_an_equals_sign
    string match -q -- '*=*' (commandline -ct)
end

# Meta-stuff
complete -c eza -l version -d "Show version of eza"
complete -c eza -s v -d "Sort numerically within names, as ls -v does (the default)"
complete -c eza -l help -d "Show list of command-line options"
complete -c eza -l config -d "Load options from specified configuration file" -r -F
complete -c eza -l no-config -d "Do not load any configuration files"
complete -c eza -l completions -d "Print the completion script for a shell and exit" -x -a "bash zsh fish nushell powershell"

# Display options
complete -c eza -s 1 -l oneline -d "Display one entry per line"
complete -c eza -s l -l long -d "Display extended file metadata as a table"
complete -c eza -s G -l grid -d "Display entries in a grid"
complete -c eza -s x -l across -d "Sort the grid across, rather than downwards"
complete -c eza -s R -l recurse -d "Recurse into directories"
complete -c eza -l json -d "Output file listing and metadata as structured JSON"
complete -c eza -l explain -d "List each entry with the rules behind its color and icon"
complete -c eza -l spacing -d "Number of spaces between columns in grid views" -r
complete -c eza -s T -l tree -d "Recurse into directories as a tree"
complete -c eza -s X -l dereference -d "Dereference symbolic links when displaying file information"
complete -c eza -s F -l classify -d "Display type indicator by file names"
complete -c eza -l classify -d "Display type indicator by file names" -x -n "__eza_value_follows_an_equals_sign" -a "
    always\t'Always display type indicators'
    auto\t'Display type indicators if standard output is a terminal'
    automatic\t'Display type indicators if standard output is a terminal'
    never\t'Never display type indicators'
"
complete -c eza -l color -l colour -d "When to use terminal colors"
complete -c eza -l color \
    -l colour -d "When to use terminal colors" -x -n "__eza_value_follows_an_equals_sign" -a "
    always\t'Always use color'
    auto\t'Use color if standard output is a terminal'
    automatic\t'Use color if standard output is a terminal'
    never\t'Never use color'
"
complete -c eza -l color-scale -l colour-scale -d "Highlight levels 'field' distinctly"
complete -c eza -l color-scale \
    -l colour-scale -d "Highlight levels 'field' distinctly" -x -n "__eza_value_follows_an_equals_sign" -a "
    all\t''
    age\t''
    size\t''
"
complete -c eza -l color-scale-mode \
    -l colour-scale-mode \
    -d "Use gradient or fixed colors in --color-scale" -x -a "
    fixed\t'Highlight based on fixed colors'
    gradient\t'Highlight based \'field\' in relation to other files'
"
complete -c eza -l theme -d "Use the named theme from the themes folder" -x
complete -c eza -l icons -d "When to display icons"
complete -c eza -l icons -d "When to display icons" -x -n "__eza_value_follows_an_equals_sign" -a "
  always\t'Always display icons'
  auto\t'Display icons if standard output is a terminal'
  automatic\t'Display icons if standard output is a terminal'
  never\t'Never display icons'
"
complete -c eza -l probe-empty-dirs -d "When to probe directories for emptiness"
complete -c eza -l probe-empty-dirs -d "When to probe directories for emptiness" -x -n "__eza_value_follows_an_equals_sign" -a "
  always\t'Always probe directories, including remote/FUSE/automount'
  auto\t'Probe local directories; skip remote/FUSE/automount unless allowed'
  automatic\t'Probe local directories; skip remote/FUSE/automount unless allowed'
  never\t'Never probe directories for emptiness'
"
complete -c eza -l quotes -d "When to quote filenames"
complete -c eza -l quotes -d "When to quote filenames" -x -n "__eza_value_follows_an_equals_sign" -a "
  always\t'Quote every filename'
  auto\t'Quote filenames that contain spaces or quotes'
  automatic\t'Quote filenames that contain spaces or quotes'
  never\t'Never quote filenames'
"
complete -c eza -l no-quotes -d "Don't quote file names with spaces"
complete -c eza -s N -l literal -d "Print file names without quoting, as ls -N does"
complete -c eza -l short-nix -d "Abbreviate Nix store hashes in file names and paths"
complete -c eza -l no-symlink-targets -d "Do not show symlink targets"
complete -c eza -l summary -d "Display total summary statistics of entries"
complete -c eza -l hyperlink -d "When to display entries as hyperlinks"
complete -c eza -l hyperlink -d "When to display entries as hyperlinks" -x -n "__eza_value_follows_an_equals_sign" -a "
  always\t'Always display entries as hyperlinks'
  auto\t'Display hyperlinks if standard output is a terminal'
  automatic\t'Display hyperlinks if standard output is a terminal'
  never\t'Never display entries as hyperlinks'
"
complete -c eza -l follow-symlinks -d "Drill down into symbolic links that point to directories"
complete -c eza -l zero -d "End each output line with NUL, not newline (raw unquoted names)"
complete -c eza -l one-file-system -d "Do not cross filesystem boundaries when recursing or computing total size"
complete -c eza -l absolute -d "Display entries with their absolute path"
complete -c eza -l absolute -d "Display entries with their absolute path" -x -n "__eza_value_follows_an_equals_sign" -a "
  on\t'Show absolute path for listed entries'
  follow\t'Show absolute path with followed symlinks'
  off\t'Do not show the absolute path'
"
complete -c eza -l smart-group -d "Only show group if it has a different name from owner (with --group)"
complete -c eza -l owner-width -d "Cut user and group names wider than COLS columns" -x
complete -c eza -l mime-types -d "Determine file MIME types to better inform styling decisions (unix only)"

# Filtering and sorting options
complete -c eza -l group-directories-first -d "Sort directories before other files"
complete -c eza -l group-directories-last -d "Sort directories after other files"
complete -c eza -l group-dotfiles-first -d "Sort dotfiles before other files"
complete -c eza -l inspect-archives -d "List the contents of supported archives (.tar, .zip) in long view"
complete -c eza -l ignore-submodule-contents -d "Do not list contents of submodules"
complete -c eza -s W -l warn-hidden -d "Print a tally of hidden and ignored items; twice to always print"
complete -c eza -l no-extended -d "Do not show a marker if a file's extended attributes exist"
complete -c eza -l git-ignore -d "Ignore files mentioned in '.gitignore'"
complete -c eza -l no-git-ignore -d "Do not ignore files mentioned in '.gitignore'"
complete -c eza -l cachedir-ignore -d "Ignore directories with a 'CACHEDIR.TAG' file"
complete -c eza -l since -d "Filter and display only files created or modified within duration window" -r
complete -c eza -s a -l all -d "Show hidden and 'dot' files. Use this twice to also show the '.' and '..' directories"
complete -c eza -s A -l almost-all -d "Equivalent to --all; included for compatibility with `ls -A`"
complete -c eza -l show-dotfiles -d "Show dot-prefixed files without showing other hidden files"
complete -c eza -l no-system -d "Do not show system files (Windows only)"
complete -c eza -l no-hidden-attrib -d "Do not show entries with the Windows hidden attribute (Windows only)"
complete -c eza -l no-hidden-links -d "Do not show Windows hidden profile links / junctions (Windows only)"
complete -c eza -s d -l treat-dirs-as-files -d "List directories like regular files"
complete -c eza -s L -l level -d "Limit the depth of recursion" -x -a "1 2 3 4 5 6 7 8 9"
complete -c eza -l code -d "Summarise lines of code by language"
complete -c eza -l code -d "Summarise lines of code by language" -x -n "__eza_value_follows_an_equals_sign" -a "lines percent both"
complete -c eza -s w -l width -d "Limits column output of grid, 0 implies auto-width"
complete -c eza -s r -l reverse -d "Reverse the sort order"
complete -c eza -s s -l sort -d "Which field to sort by" -x -a "
    accessed\t'Sort by file accessed time'
    age\t'Sort by file modified time (newest first)'
    changed\t'Sort by changed time'
    created\t'Sort by file created time'
    date\t'Sort by file modified time'
    ext\t'Sort by file extension'
    Ext\t'Sort by file extension (uppercase first)'
    extension\t'Sort by file extension'
    Extension\t'Sort by file extension (uppercase first)'
    filename\t'Sort by filename'
    Filename\t'Sort by filename (uppercase first)'
    inode\t'Sort by file inode'
    lexicographic\t'Sort by filename, code point by code point'
    Lexicographic\t'Sort by filename, code point by code point (uppercase first)'
    lex\t'Sort by filename, code point by code point'
    Lex\t'Sort by filename, code point by code point (uppercase first)'
    lg\t'Sort by filename, code point by code point'
    Lg\t'Sort by filename, code point by code point (uppercase first)'
    mod\t'Sort by file modified time'
    modified\t'Sort by file modified time'
    name\t'Sort by filename'
    Name\t'Sort by filename (uppercase first)'
    new\t'Sort by file modified time (newest first)'
    newest\t'Sort by file modified time (newest first)'
    none\t'Do not sort files at all'
    old\t'Sort by file modified time'
    oldest\t'Sort by file modified time'
    path\t'Sort by file path'
    Path\t'Sort by file path (uppercase first)'
    relative-path\t'Sort by relative file path'
    Relative-path\t'Sort by relative file path (uppercase first)'
    Relative-Path\t'Sort by relative file path (uppercase first)'
    relpath\t'Sort by relative file path'
    Relpath\t'Sort by relative file path (uppercase first)'
    relative_path\t'Sort by relative file path'
    Relative_path\t'Sort by relative file path (uppercase first)'
    size\t'Sort by file size'
    code\t'Sort by lines of code'
    filesize\t'Sort by file size'
    lines\t'Sort by lines of code'
    loc\t'Sort by lines of code'
    percent\t'Sort by code percentage'
    percentage\t'Sort by code percentage'
    block\t'Sort by file block size'
    blocks\t'Sort by file block size'
    blocksize\t'Sort by file block size'
    time\t'Sort by file modified time'
    type\t'Sort by file type'
"

complete -c eza -s I -l ignore-glob -d "Ignore files that match these glob patterns" -r
complete -c eza -l ignore-glob-ci -d "Ignore files that match these glob patterns case-insensitively" -r
complete -c eza -l include-glob -d "List only the files that match these glob patterns" -r
complete -c eza -s D -l only-dirs -d "List only directories"
complete -c eza -s f -l only-files -d "List only files"
complete -c eza -l show-symlinks -d "Explicitly show symbolic links (For use with --only-dirs | --only-files)"
complete -c eza -l no-symlinks -d "Do not show symbolic links"

# Long view options
complete -c eza -s b -l binary -d "List file sizes with binary prefixes"
complete -c eza -s B -l bytes -d "List file sizes in bytes, without any prefixes"
complete -c eza -s g -l group -d "List each file's group"
complete -c eza -s h -l header -d "Add a header row to each column"
complete -c eza -s H -l links -d "List each file's number of hard links"
complete -c eza -s i -l inode -d "List each file's inode number"
complete -c eza -l loc -d "Add lines-of-code and language columns"
complete -c eza -l loc -d "Add lines-of-code and language columns" -x -n "__eza_value_follows_an_equals_sign" -a "lines percent both"
complete -c eza -s S -l blocksize -d "List the allocated size of each file, in bytes"
complete -c eza -l blocks -d "List the allocated size of each file, in blocks"
complete -c eza -s t -l time -d "Which timestamp field to list" -x -a "
    modified\t'Display modified time'
    mod\t'Display modified time'
    m\t'Display modified time'
    changed\t'Display changed time'
    accessed\t'Display accessed time'
    created\t'Display created time'
"
complete -c eza -s m -l modified -d "Use the modified timestamp field"
complete -c eza -s n -l numeric -d "List numeric user and group IDs."
complete -c eza -l changed -d "Use the changed timestamp field"
complete -c eza -s u -l accessed -d "Use the accessed timestamp field"
complete -c eza -s U -l created -d "Use the created timestamp field"
complete -c eza -l utc -d "Show the time in the UTC timezone"
complete -c eza -l time-style -d "How to format timestamps" -x -a "
    default\t'Use the default time style'
    iso\t'Display brief ISO timestamps'
    long-iso\t'Display longer ISO timestamps, up to the minute'
    full-iso\t'Display full ISO timestamps, up to the nanosecond'
    relative\t'Display relative timestamps'
    +FORMAT\t'Use custom time style'
"
complete -c eza -l total-size -d "Show recursive directory size (unix only)"
complete -c eza -l no-permissions -d "Suppress the permissions field"
complete -c eza -s o -l octal-permissions -d "List each file's permission in octal format"
complete -c eza -l no-filesize -d "Suppress the filesize field"
complete -c eza -l size-digits -d "Number of digits to display for file sizes (1..=8)"
complete -c eza -l digits -d "Number of digits to display for file sizes (1..=8)"
complete -c eza -l percent-digits -d "Number of decimal digits to display for percentages (0..=8)"
complete -c eza -l precision-percent -d "Number of decimal digits to display for percentages (0..=8)"
complete -c eza -l no-user -d "Suppress the user field"
complete -c eza -l no-time -d "Suppress the time field"
complete -c eza -l no-language -d "Suppress the language field in --loc"
complete -c eza -s M -l mounts -d "Show mount details"
complete -c eza -l stdin -d "When piping to eza. Read file names from stdin"
complete -c eza -l stdin0 -d "Like --stdin, but paths are separated by NUL"
complete -c eza -l print-total -d "Display total number of entries"

# Optional extras
complete -c eza -l git -d "List each file's Git status, if tracked"
complete -c eza -l git-glyphs -d "Display Git status with Nerd Font glyphs / icons"
complete -c eza -l no-git -d "Suppress Git status"
complete -c eza -l git-repos -d "List each git-repos status and branch name"
complete -c eza -l git-repos-no-status -d "List each git-repos branch name (much faster)"
complete -c eza -s '@' -l extended -d "List each file's extended attributes and sizes"
complete -c eza -s Z -l context -d "List each file's security context"
complete -c eza -s O -l flags -d "List file flags (Linux, macOS, BSD, and Windows)"
complete -c eza -s e -l tags -d "List each file's color tags stored in extended attributes"
