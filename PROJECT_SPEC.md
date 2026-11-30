# PROJECT_SPEC

Personal Ibadah Record. The single source for what this project is and how it is laid out. Generated tree below (run `./scripts/` and see `docs/` for details).

* Stack: Rust only. Iced (WASM) frontend, hyper gateway, Turso (libSQL) storage, no other framework. Standard: `rust-web-app-architecture`; deviations: `docs/adr/`.
* Crates: `configs` `database` `shared` `auth` `backend` `gateway` `query_engine` `analytics` `frontend` `worker` `tests`; `bench/` is a separate workspace.
* Rules enforced by `scripts/check_deps.sh`; build by `scripts/build_wasm.sh`.

## Directory tree

```
analytics
  src
assets
auth
  src
backend
  src
    audit
    core
    domain
    exports
    jobs
    outbox
    reports
    repositories
    services
    settings
bench
  src
configs
  src
database
  src
    bin
docs
  adr
  testing
frontend
  src
    app
    components
      alert
      avatar
      badge
      breadcrumb
      button
      card
      chart
      checkbox
      data_table
      date_picker
      dialog
      drawer
      empty_state
      form
      icon
      illustration
      input
      label
      menu
      pagination
      progress
      search
      section_header
      select
      separator
      sidebar
      spinner
      switch
      tabs
      toast
      toolbar
      top_bar
      {icon,button,badge,avatar,card,separator,label,input,checkbox,switch,select}
    layouts
    modules
      admin
    navigation
    services
    theme
      fonts
      icons
    universal_query
gateway
  src
    handlers
query_engine
  src
scripts
shared
  src
    modules
tests
  authorization
  concurrency
  contract
  drills
  e2e
  fault
  jobs
  live
  query_engine
  security
  services
  support
worker
  src
```

Lucide icons (`frontend/src/theme/icons/*.svg`, ISC) and the OFL fonts (`frontend/src/theme/fonts/`) are embedded; their licences sit next to them.
