# Surface mesh fiber orientation painter
## Overview
This is a standalone tool to :
	- Open a mesh
	- Visualize it
	- Select faces on it and define a fiber orientation for these faces (click to select, second click to define orientation)
	- Interpolate the fiber orientation
	- Export the final mesh
	
## Inputs
The tool must allow the user to open a mesh in vtk, ply or obj format

## Outputs
The software must allow several export types:
	- VTK
	- json (custom format)
	
# Architecture
The tool must be low footprint and fast.
Use rust + webGL (Tauri).

# Design choices
Fiber orientation are given as a 2x2 tensor per face, living in the tangent plane, and non-oriented. (symmetric tensor) 
Interpolate scattered values on the mesh, method of your choice. 

# Comments
You have an example mesh in assets
