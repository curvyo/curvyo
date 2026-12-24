# The Curvyo cloud as a container image (specs/yccg-cloud criterion 96, adrs.md §e.1): copy-only.
# Nothing is compiled here; the context is target/cloud-image/ as scripts/cloud-image-context.sh
# writes it (the static musl binary per architecture, the web app, the licences, the volume's
# mount point), so both architectures are the same zigbuild outputs:
#
#   (cd frontend && npm run build:wasm && npm run build)
#   scripts/cloud-image-context.sh amd64 arm64
#   docker buildx build -f curvyo-sync-server/Dockerfile --platform linux/amd64,linux/arm64 \
#     --sbom=true --provenance=true -t ghcr.io/curvyo/curvyo-sync-server:<version> target/cloud-image
#
# A distroless nonroot base: no shell, uid 65532. The server writes nothing outside `/data`, so the
# container runs with a read-only root file system (`read_only: true`, `docker run --read-only`).

FROM gcr.io/distroless/static-debian12:nonroot
ARG TARGETARCH
COPY ${TARGETARCH}/curvyo-sync-server /curvyo-sync-server
# The volume's mount point belongs to the image's user, so a fresh named volume is writable.
COPY --chown=65532:65532 data /data
COPY web /usr/share/curvyo-cloud/web
COPY licenses /licenses
USER 65532:65532
# No listen address is baked in (R-SYS-015, ADR 7xv5 decision 5): the server keeps its loopback
# default, and whoever wants it reachable from another container sets CURVYO_SYNC_LISTEN on
# purpose (docs/guides/cloud-operations.md).
ENV CURVYO_SYNC_DATA=/data
ENV CURVYO_SYNC_WEB=/usr/share/curvyo-cloud/web
VOLUME ["/data"]
EXPOSE 8787
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD ["/curvyo-sync-server", "healthcheck"]
ENTRYPOINT ["/curvyo-sync-server"]
