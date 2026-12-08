#!/bin/sh
# Points .git/hooks/pre-commit at tools/hooks/pre-commit (the LFS hooks there are kept).
top=$(git rev-parse --show-toplevel)
hooks=$(git rev-parse --git-common-dir)/hooks
printf '#!/bin/sh\nexec "%s/tools/hooks/pre-commit" "$@"\n' "$top" > "$hooks/pre-commit"
chmod +x "$hooks/pre-commit" "$top/tools/hooks/pre-commit"
echo "pre-commit hook installed in $hooks"
