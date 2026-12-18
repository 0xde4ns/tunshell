FROM rust:1.100.1-alpine3.25 AS build

ARG RUN_TESTS

ENV RUSTFLAGS="--cfg alpine"

RUN apk add --no-cache musl-dev
RUN mkdir /app/

COPY . /app/

WORKDIR /app/tunshell-client

RUN if [ "${RUN_TESTS}" = "true" ]; then cargo test --locked; fi
RUN cargo build --release --locked

FROM alpine:3.25
RUN mkdir /app/

COPY --from=build /app/target/release/client /app/client
RUN chmod +x /app/client

WORKDIR /app

ENTRYPOINT [ "/app/client" ]
