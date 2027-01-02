# Let login shells find apps that tetron-appstore, Go, cargo and Homebrew
# installed. The folders go to the end, so nothing in them replaces a command of
# the system. Read by sh and bash; zsh and fish do not read /etc/profile.d.
if [ -n "$HOME" ]; then
	for _tap in "$HOME/.local/bin" "$HOME/go/bin" "$HOME/.cargo/bin" \
		/home/linuxbrew/.linuxbrew/bin "$HOME/.linuxbrew/bin"; do
		case ":$PATH:" in *":$_tap:"*) continue ;; esac
		# The Store's own folder also before it exists: the first app makes it.
		if [ -d "$_tap" ] || [ "$_tap" = "$HOME/.local/bin" ]; then
			PATH="$PATH:$_tap"
		fi
	done
	unset _tap
	export PATH
fi
