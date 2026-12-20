set -e
cd /workspace
mkdir -p deps/{lists/partial,archives/partial,root}
cd deps
echo 'deb https://deb.debian.org/debian trixie main' > sources.list
opts=(-o Debug::NoLocking=true -o Dir::Etc::sourcelist=$PWD/sources.list -o Dir::Etc::sourceparts=- -o Dir::State::lists=$PWD/lists -o Dir::Cache::archives=$PWD/archives)
apt-get "${opts[@]}" update
apt-get "${opts[@]}" install --no-install-recommends --download-only -y libwebkit2gtk-4.1-dev xvfb xauth bubblewrap dbus-daemon
for f in archives/*.deb; do dpkg-deb -x "$f" root; done
# Resolve development symlinks whose runtime libraries are already installed.
for link in root/usr/lib/x86_64-linux-gnu/*.so; do
  if [[ -L $link && ! -e $link ]]; then
    system=/usr/lib/x86_64-linux-gnu/$(basename "$(readlink "$link")")
    if [[ -f $system ]]; then ln -sfn "$system" "$link"; fi
  fi
done
