FROM rust:1.100.1-alpine3.25

ENV RUSTFLAGS="--cfg alpine"

RUN apk add --no-cache musl-dev openssl-dev sqlite-dev
RUN cargo install cargo-watch --version 8.5.3 --locked

WORKDIR /app/tunshell-server

CMD [ "cargo", "watch", "-x", "test --locked", "-x", "run --locked" ]
