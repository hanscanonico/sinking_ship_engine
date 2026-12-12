# syntax=docker/dockerfile:1
#
# Last One Dry on Shoal's headless server for the mini PC (ADR 0118 items 13, 15), built from
# this checkout: the build stage compiles `last_one_dry_server` for Linux, and the runtime stage
# holds the binary and the data it reads, as a non-root user, with no shell or package manager.
# deploy/compose.yml builds it with the repository root as the context
# (Dockerfile.dockerignore beside this file keeps the context small).
#
# Untested: written on a machine without Docker. deploy/README.md says what to check on the
# first build.

# The Rust rust-toolchain.toml names, installed by rustup from it (the minimal profile: no
# rustfmt or clippy, which the build never runs), so the pin lives in that file alone.
FROM debian:bookworm-slim AS build
RUN apt-get update \
	&& apt-get install -y --no-install-recommends ca-certificates curl gcc libc6-dev \
	&& rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
	| sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
WORKDIR /src
# The toolchain first, a layer of its own: a change to the code builds on it. Its components
# line struck out, so rustup fetches none of them, here or as cargo runs below.
COPY rust-toolchain.toml ./
RUN sed -i '/^components/d' rust-toolchain.toml \
	&& rustup toolchain install --profile minimal \
		"$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)"
# The whole workspace (cargo reads every member's manifest), less what the dockerignore leaves
# out. OPT_LEVEL 2 is the fallback should rustc segfault at 3 (deploy/README.md).
ARG OPT_LEVEL=3
COPY . .
RUN sed -i '/^components/d' rust-toolchain.toml \
	&& CARGO_PROFILE_DIST_OPT_LEVEL=${OPT_LEVEL} \
		cargo build --locked --profile dist -p server --bin last_one_dry_server
# What the server reads at run time: the data, but for the menus' words (data/locale).
RUN mkdir -p /out \
	&& cp target/dist/last_one_dry_server /out/ \
	&& cp -r data /out/data \
	&& rm -rf /out/data/locale


# glibc and libgcc (a Rust binary unwinds through it), nothing else: no shell.
FROM gcr.io/distroless/cc-debian12:nonroot AS server
COPY --from=build /out/ /app/
USER nonroot
# ServerRules' port; nothing publishes it: the proxy reaches it on the game network.
EXPOSE 47923
# The data beside the binary (shoal_paths finds /app/data); every address of the container, as
# only the game network reaches it.
ENTRYPOINT ["/app/last_one_dry_server"]
CMD ["--bind=0.0.0.0"]
