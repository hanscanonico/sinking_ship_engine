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

# Rust as rust-toolchain.toml pins it (its channel): change both together.
ARG RUST_VERSION=1.100.1

FROM rust:${RUST_VERSION}-slim-bookworm AS build
WORKDIR /src
# The whole workspace (cargo reads every member's manifest), less what the dockerignore leaves
# out; rust-toolchain.toml among it, which would have rustup fetch its components: the image's
# toolchain is the same Rust.
COPY . .
RUN rm -f rust-toolchain.toml \
	&& cargo build --locked --profile dist -p server --bin last_one_dry_server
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
