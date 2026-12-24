package main

import (
	"fmt"
	"strings"
)

func (p *plan) deleteTask(path string, id int, args []string) error {
	if id == 1 {
		return fmt.Errorf("the root task cannot be deleted")
	}
	recursive := len(args) == 1 && args[0] == "--recursive"
	if len(args) != 0 && !recursive {
		return fmt.Errorf("usage: delete [--recursive]")
	}

	children := make(map[int][]int)
	for i, task := range p.Tasks {
		if !task.Deleted {
			children[task.Parent] = append(children[task.Parent], i+1)
		}
	}
	if len(children[id]) > 0 && !recursive {
		return fmt.Errorf("task %d has subtasks; use delete --recursive to delete the branch", id)
	}
	remove := map[int]bool{id: true}
	queue := []int{id}
	for i := 0; i < len(queue); i++ {
		for _, child := range children[queue[i]] {
			remove[child] = true
			queue = append(queue, child)
		}
	}
	var dependents []string
	for i, task := range p.Tasks {
		if task.Deleted || remove[i+1] {
			continue
		}
		for _, dependency := range task.Blockers {
			if remove[dependency] {
				dependents = append(dependents, fmt.Sprintf("%d", i+1))
				break
			}
		}
	}
	if len(dependents) > 0 {
		return fmt.Errorf("update dependencies on tasks %s before deleting", strings.Join(dependents, ", "))
	}

	parent := p.Tasks[id-1].Parent
	if remove[p.Current] {
		p.Current = parent
	}
	for taskID := range remove {
		// Keep the index reserved without retaining the deleted task's data.
		// A negative parent keeps older webxdc versions from rendering this slot.
		p.Tasks[taskID-1] = task{Deleted: true, Parent: -1}
	}
	if err := p.save(path); err != nil {
		return err
	}
	if len(remove) == 1 {
		fmt.Printf("Deleted task %d.\n", id)
	} else {
		fmt.Printf("Deleted task %d and %d subtasks.\n", id, len(remove)-1)
	}
	return nil
}
