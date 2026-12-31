FROM rust:1-slim AS build
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev unrar-free p7zip-full \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
RUN cargo build --release -p cf-cli

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates unrar-free p7zip-full \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/combo-forge /usr/local/bin/combo-forge
RUN useradd -r -m -d /var/lib/combo-forge cf
USER cf
WORKDIR /var/lib/combo-forge
ENV COMBO_FORGE_STORE=/var/lib/combo-forge/combo_forge.sqlite3
ENV COMBO_FORGE_TG_SPOOL=/var/lib/combo-forge/spool
ENTRYPOINT ["combo-forge"]
CMD ["--config", "/etc/combo-forge/config.toml", "bot"]
