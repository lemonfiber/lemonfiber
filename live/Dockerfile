FROM docker:29-cli AS cli
FROM ubuntu:24.04
RUN apt-get update -qq && apt-get install -qq -y ca-certificates python3 git openssl >/dev/null
COPY --from=cli /usr/local/bin/docker /usr/local/bin/docker
COPY --from=cli /usr/local/libexec/docker/cli-plugins/docker-compose /usr/local/libexec/docker/cli-plugins/docker-compose
