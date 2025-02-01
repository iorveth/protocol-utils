struct LocalNetwork {
    /// Docker manager
    docker: DockerManager,
    /// VcApi for OC and governance
    vc_api: VcApi,
    path_to_docker_compose: PathBuf,
}