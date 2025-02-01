// Network config
// - spinning up the network
// - getting vc / vp files from apis
// - adding key to docker container
// - setup OC
// - run small number of tests (querying contracts, creating an abstract-account)
//
struct LocalNetwork {
    /// Docker manager
    docker: DockerManager,
    /// VcApi for OC and governance
    vc_api: VcApi,
    path_to_docker_compose: PathBuf,
}
