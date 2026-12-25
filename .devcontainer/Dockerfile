# Sandbox image for verify.sh (fork only; see AGENTS.md).
FROM rust:1.100.1-trixie

# E2B runs each step in a login shell, which resets PATH: the steps set it.
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo

RUN apt-get update \
 && apt-get install -y --no-install-recommends libgtk-3-dev libxkbcommon-dev libwayland-dev \
    libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libssl-dev libasound2-dev \
    cmake clang python3 fonts-dejavu-core \
 && rm -rf /var/lib/apt/lists/* \
 && export PATH=/usr/local/cargo/bin:$PATH \
 && rustup component add rustfmt clippy \
 && rustup target add wasm32-unknown-unknown

RUN curl -fsSLo /tmp/nextest.tgz https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-0.9.154/cargo-nextest-0.9.154-x86_64-unknown-linux-gnu.tar.gz \
 && echo "4168dffaa1d41dd9490c7027e4f59fe654d0a139cebcc96bf418d42c7c4b0e31  /tmp/nextest.tgz" | sha256sum -c - \
 && tar -xzf /tmp/nextest.tgz -C /usr/local/cargo/bin \
 && rm /tmp/nextest.tgz

# Compile the dependencies once, from a fixed upstream commit. The layers are
# cached: a run then builds only the crates of this repository. Move SEED when
# Cargo.lock has drifted far from it. The flags must match verify.sh.
ENV SEED=8d2aaf151d6895723414ea104c944da611ac866b
ENV CARGO_TARGET_DIR=/opt/target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
RUN export PATH=/usr/local/cargo/bin:$PATH \
 && git init -q /opt/seed && cd /opt/seed \
 && git fetch -q --depth 1 https://github.com/iairu/notepadex.git "$SEED" && git checkout -q FETCH_HEAD \
 && cargo fetch --locked
RUN export PATH=/usr/local/cargo/bin:$PATH && cd /opt/seed \
 && cargo test --workspace --all-targets --locked --no-run
RUN export PATH=/usr/local/cargo/bin:$PATH && cd /opt/seed \
 && cargo clippy --workspace --all-targets --locked
RUN export PATH=/usr/local/cargo/bin:$PATH && cd /opt/seed \
 && export CFLAGS_wasm32_unknown_unknown=-I/opt/seed/crates/nex-syntax/wasm/include \
 && cargo clippy -p notepadex --target wasm32-unknown-unknown --locked \
 && cd / && rm -rf /opt/seed

# The serif font that fontconfig names first: text in SVG pictures needs it.
# (Here, so that the layers above stay cached.)
RUN apt-get update \
 && apt-get install -y --no-install-recommends fonts-noto-core \
 && rm -rf /var/lib/apt/lists/*
