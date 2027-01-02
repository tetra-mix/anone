# The oldest Linux that the app runs on. What is built on a newer one does not start there. Ubuntu 22.04 would be older, but the
# WebKit that it has breaks down every now and then, and the AppImage takes that along.
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive PATH=/opt/cargo/bin:$PATH RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo
# The last two are for typing Japanese and the like in the AppImage, which takes them along.
RUN apt-get update && apt-get install -y build-essential ca-certificates clang cmake curl file git libayatana-appindicator3-dev \
    libclang-dev libgtk-layer-shell-dev librsvg2-dev libssl-dev libwebkit2gtk-4.1-dev libxdo-dev patchelf pkg-config wget xdg-utils xz-utils \
    fcitx5-frontend-gtk3 ibus-gtk3
RUN curl -fsSL https://deb.nodesource.com/setup_22.x | bash - && apt-get install -y nodejs && npm install -g pnpm@10.28.0
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
