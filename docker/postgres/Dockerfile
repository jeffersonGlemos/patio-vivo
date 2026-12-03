# Native multi-arch PostgreSQL with PostGIS and pgRouting (the upstream pgrouting image is amd64-only).
FROM postgres:17

RUN apt-get update \
    && apt-get install -y --no-install-recommends postgresql-17-postgis-3 postgresql-17-pgrouting \
    && rm -rf /var/lib/apt/lists/*
